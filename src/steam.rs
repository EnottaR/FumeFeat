use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};

use crate::platform;

#[cfg(all(windows, not(target_pointer_width = "64")))]
compile_error!("FumeFeat only supports 64-bit Windows (steamclient64.dll).");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitFailure {
    GetInstallPath,
    Load,
    CreateSteamClient,
    CreateSteamPipe,
    ConnectToGlobalUser,
    AppIdMismatch,
}

#[derive(Debug)]
pub struct InitError {
    pub failure: InitFailure,
    pub message: String,
}

impl InitError {
    fn new(failure: InitFailure, message: impl Into<String>) -> Self {
        Self { failure, message: message.into() }
    }
}

#[repr(C)]
struct CallbackMsg {
    user: i32,
    id: i32,
    param: *mut u8,
    size: i32,
}

type CreateInterfaceFn = unsafe extern "C" fn(*const c_char, *mut i32) -> *mut c_void;
type BGetCallbackFn = unsafe extern "C" fn(i32, *mut CallbackMsg, *mut u64) -> bool;
type FreeLastCallbackFn = unsafe extern "C" fn(i32) -> bool;

#[derive(Clone, Copy)]
struct Iface(*mut c_void);

impl Iface {
    fn is_null(self) -> bool {
        self.0.is_null()
    }

    unsafe fn slot<F: Copy>(self, index: usize) -> F {
        debug_assert_eq!(size_of::<F>(), size_of::<*const c_void>());
        unsafe {
            let vtable = *(self.0 as *const *const *const c_void);
            let f = *vtable.add(index);
            std::mem::transmute_copy(&f)
        }
    }
}

macro_rules! vcall {
    ($iface:expr, $idx:expr, fn($($t:ty),*) -> $r:ty $(, $a:expr)*) => {{
        let iface: Iface = $iface;
        unsafe {
            let f: unsafe extern "C" fn(*mut c_void $(, $t)*) -> $r = iface.slot($idx);
            f(iface.0 $(, $a)*)
        }
    }};
}

mod client018 {
    pub const CREATE_STEAM_PIPE: usize = 0;
    pub const RELEASE_STEAM_PIPE: usize = 1;
    pub const CONNECT_TO_GLOBAL_USER: usize = 2;
    pub const RELEASE_USER: usize = 4;
    pub const GET_ISTEAM_USER: usize = 5;
    pub const GET_ISTEAM_UTILS: usize = 9;
    pub const GET_ISTEAM_USER_STATS: usize = 13;
    pub const GET_ISTEAM_APPS: usize = 15;
}
mod user012 {
    pub const GET_STEAM_ID: usize = 2;
}
mod utils005 {
    pub const GET_APP_ID: usize = 9;
}
mod apps001 {
    pub const GET_APP_DATA: usize = 0;
}
mod apps008 {
    pub const GET_CURRENT_GAME_LANGUAGE: usize = 4;
    pub const IS_SUBSCRIBED_APP: usize = 6;
}
mod stats013 {
    pub const SET_ACHIEVEMENT: usize = 6;
    pub const CLEAR_ACHIEVEMENT: usize = 7;
    pub const GET_ACHIEVEMENT_AND_UNLOCK_TIME: usize = 8;
    pub const STORE_STATS: usize = 9;
    pub const REQUEST_USER_STATS: usize = 15;
}

const CB_APP_DATA_CHANGED: i32 = 1001;
const CB_USER_STATS_RECEIVED: i32 = 1101;

#[derive(Debug, Clone, Copy)]
pub enum Event {
    AppDataChanged { app_id: u32, result: bool },
    UserStatsReceived { game_id: u64, result: i32 },
}

pub struct Client {
    _lib: libloading::Library,
    get_callback: BGetCallbackFn,
    free_last_callback: FreeLastCallbackFn,
    client: Iface,
    user_iface: Iface,
    stats: Iface,
    apps001: Iface,
    apps008: Iface,
    pipe: i32,
    user: i32,
    install_path: PathBuf,
}

fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

impl Client {
    pub fn init(app_id: u32) -> Result<Client, InitError> {
        let install_path = platform::steam_install_path()
            .ok_or_else(|| InitError::new(InitFailure::GetInstallPath, tr!("Steam install path not found", "percorso di installazione di Steam non trovato")))?;

        if app_id != 0 {
            unsafe { std::env::set_var("SteamAppId", app_id.to_string()) };
        }

        platform::set_dll_directory(&install_path);
        let dll = install_path.join(platform::STEAM_CLIENT_DLL);
        let lib = unsafe { libloading::Library::new(&dll) }
            .map_err(|e| InitError::new(InitFailure::Load, tr!("could not load {}: {e}", "impossibile caricare {}: {e}", dll.display())))?;

        let (create_interface, get_callback, free_last_callback) = unsafe {
            let ci = *lib
                .get::<CreateInterfaceFn>(b"CreateInterface\0")
                .map_err(|e| InitError::new(InitFailure::Load, format!("CreateInterface: {e}")))?;
            let gc = *lib
                .get::<BGetCallbackFn>(b"Steam_BGetCallback\0")
                .map_err(|e| InitError::new(InitFailure::Load, format!("Steam_BGetCallback: {e}")))?;
            let fc = *lib
                .get::<FreeLastCallbackFn>(b"Steam_FreeLastCallback\0")
                .map_err(|e| InitError::new(InitFailure::Load, format!("Steam_FreeLastCallback: {e}")))?;
            (ci, gc, fc)
        };

        let version = cstring("SteamClient018");
        let client = Iface(unsafe { create_interface(version.as_ptr(), std::ptr::null_mut()) });
        if client.is_null() {
            return Err(InitError::new(InitFailure::CreateSteamClient, tr!("could not create ISteamClient018", "impossibile creare ISteamClient018")));
        }

        let pipe = vcall!(client, client018::CREATE_STEAM_PIPE, fn() -> i32);
        if pipe == 0 {
            return Err(InitError::new(InitFailure::CreateSteamPipe, tr!("could not create the Steam pipe", "impossibile creare la pipe verso Steam")));
        }

        let user = vcall!(client, client018::CONNECT_TO_GLOBAL_USER, fn(i32) -> i32, pipe);
        if user == 0 {
            vcall!(client, client018::RELEASE_STEAM_PIPE, fn(i32) -> bool, pipe);
            return Err(InitError::new(InitFailure::ConnectToGlobalUser, tr!("could not connect to the Steam user", "impossibile collegarsi all'utente Steam")));
        }

        let get_user_iface = |idx: usize, name: &str| -> Iface {
            let v = cstring(name);
            Iface(vcall!(client, idx, fn(i32, i32, *const c_char) -> *mut c_void, user, pipe, v.as_ptr()))
        };

        let utils = {
            let v = cstring("SteamUtils005");
            Iface(vcall!(client, client018::GET_ISTEAM_UTILS, fn(i32, *const c_char) -> *mut c_void, pipe, v.as_ptr()))
        };
        let user_iface = get_user_iface(client018::GET_ISTEAM_USER, "SteamUser012");
        let stats = get_user_iface(client018::GET_ISTEAM_USER_STATS, "STEAMUSERSTATS_INTERFACE_VERSION013");
        let apps001 = get_user_iface(client018::GET_ISTEAM_APPS, "STEAMAPPS_INTERFACE_VERSION001");
        let apps008 = get_user_iface(client018::GET_ISTEAM_APPS, "STEAMAPPS_INTERFACE_VERSION008");

        let mut this = Client {
            _lib: lib,
            get_callback,
            free_last_callback,
            client,
            user_iface,
            stats,
            apps001,
            apps008,
            pipe,
            user,
            install_path,
        };

        if [utils, user_iface, stats, apps001, apps008].iter().any(|i| i.is_null()) {
            this.release();
            return Err(InitError::new(InitFailure::CreateSteamClient, tr!("Steam interface not available", "interfaccia Steam non disponibile")));
        }

        if app_id != 0 {
            let actual = vcall!(utils, utils005::GET_APP_ID, fn() -> u32);
            if actual != app_id {
                this.release();
                return Err(InitError::new(InitFailure::AppIdMismatch, tr!("app ID mismatch ({actual} instead of {app_id})", "app ID diverso ({actual} invece di {app_id})")));
            }
        }

        Ok(this)
    }

    fn release(&mut self) {
        if self.pipe != 0 {
            if self.user != 0 {
                vcall!(self.client, client018::RELEASE_USER, fn(i32, i32) -> (), self.pipe, self.user);
                self.user = 0;
            }
            vcall!(self.client, client018::RELEASE_STEAM_PIPE, fn(i32) -> bool, self.pipe);
            self.pipe = 0;
        }
    }

    pub fn install_path(&self) -> &Path {
        &self.install_path
    }

    pub fn poll_events(&self) -> Vec<Event> {
        let mut out = Vec::new();
        let mut msg = CallbackMsg { user: 0, id: 0, param: std::ptr::null_mut(), size: 0 };
        let mut call = 0u64;
        while unsafe { (self.get_callback)(self.pipe, &mut msg, &mut call) } {
            let size = msg.size.max(0) as usize;
            if !msg.param.is_null() {
                let data = unsafe { std::slice::from_raw_parts(msg.param, size) };
                match msg.id {
                    CB_APP_DATA_CHANGED if size >= 5 => out.push(Event::AppDataChanged {
                        app_id: u32::from_le_bytes(data[0..4].try_into().unwrap()),
                        result: data[4] != 0,
                    }),
                    CB_USER_STATS_RECEIVED if size >= 12 => out.push(Event::UserStatsReceived {
                        game_id: u64::from_le_bytes(data[0..8].try_into().unwrap()),
                        result: i32::from_le_bytes(data[8..12].try_into().unwrap()),
                    }),
                    _ => {}
                }
            }
            unsafe { (self.free_last_callback)(self.pipe) };
        }
        out
    }

    pub fn steam_id(&self) -> u64 {
        let mut id = 0u64;
        vcall!(self.user_iface, user012::GET_STEAM_ID, fn(*mut u64) -> *mut u64, &mut id);
        id
    }

    pub fn app_data(&self, app_id: u32, key: &str) -> Option<String> {
        let key = cstring(key);
        let mut buf = vec![0u8; 1024];
        let n = vcall!(
            self.apps001,
            apps001::GET_APP_DATA,
            fn(u32, *const c_char, *mut c_char, i32) -> i32,
            app_id,
            key.as_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len() as i32
        );
        if n == 0 {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let s = String::from_utf8_lossy(&buf[..end]).into_owned();
        (!s.is_empty()).then_some(s)
    }

    pub fn current_game_language(&self) -> String {
        let p = vcall!(self.apps008, apps008::GET_CURRENT_GAME_LANGUAGE, fn() -> *const c_char);
        if p.is_null() {
            return "english".into();
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        if s.is_empty() { "english".into() } else { s }
    }

    pub fn is_subscribed_app(&self, app_id: u32) -> bool {
        vcall!(self.apps008, apps008::IS_SUBSCRIBED_APP, fn(u32) -> bool, app_id)
    }

    pub fn request_user_stats(&self, steam_id: u64) -> bool {
        vcall!(self.stats, stats013::REQUEST_USER_STATS, fn(u64) -> u64, steam_id) != 0
    }

    pub fn achievement_and_unlock_time(&self, name: &str) -> Option<(bool, u32)> {
        let name = cstring(name);
        let mut achieved = false;
        let mut time = 0u32;
        let ok = vcall!(
            self.stats,
            stats013::GET_ACHIEVEMENT_AND_UNLOCK_TIME,
            fn(*const c_char, *mut bool, *mut u32) -> bool,
            name.as_ptr(),
            &mut achieved,
            &mut time
        );
        ok.then_some((achieved, time))
    }

    pub fn set_achievement(&self, name: &str, state: bool) -> bool {
        let name = cstring(name);
        let idx = if state { stats013::SET_ACHIEVEMENT } else { stats013::CLEAR_ACHIEVEMENT };
        vcall!(self.stats, idx, fn(*const c_char) -> bool, name.as_ptr())
    }

    pub fn store_stats(&self) -> bool {
        vcall!(self.stats, stats013::STORE_STATS, fn() -> bool)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.release();
    }
}
