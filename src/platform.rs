use std::path::PathBuf;

#[cfg(any(windows, fumefeat_check_windows))]
mod win {
    use std::ffi::c_void;

    pub type Hkey = *mut c_void;
    pub const HKEY_CURRENT_USER: Hkey = 0x8000_0001u32 as usize as Hkey;
    pub const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002u32 as usize as Hkey;
    pub const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    pub const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    pub const MB_OK: u32 = 0x0000_0000;
    pub const MB_ICONERROR: u32 = 0x0000_0010;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegGetValueW(
            hkey: Hkey,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            ty: *mut u32,
            data: *mut c_void,
            data_len: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn SetDllDirectoryW(path: *const u16) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, win_ini: u32) -> i32;
        pub fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, ty: u32) -> i32;
    }

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn reg_string(root: Hkey, sub_key: &str, value: &str) -> Option<String> {
        let sub_key = wide(sub_key);
        let value = wide(value);
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let rc = unsafe {
            RegGetValueW(
                root,
                sub_key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if rc != 0 {
            return None;
        }
        let chars = (len as usize / 2).min(buf.len());
        let end = buf[..chars].iter().position(|&c| c == 0).unwrap_or(chars);
        let s = String::from_utf16_lossy(&buf[..end]);
        (!s.is_empty()).then_some(s)
    }
}

#[cfg(any(windows, fumefeat_check_windows))]
pub fn steam_install_path() -> Option<PathBuf> {
    use win::*;
    for key in ["SOFTWARE\\WOW6432Node\\Valve\\Steam", "SOFTWARE\\Valve\\Steam"] {
        if let Some(p) = reg_string(HKEY_LOCAL_MACHINE, key, "InstallPath") {
            return Some(PathBuf::from(p));
        }
    }
    reg_string(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath")
        .map(|p| PathBuf::from(p.replace('/', "\\")))
}

#[cfg(not(any(windows, fumefeat_check_windows)))]
pub fn steam_install_path() -> Option<PathBuf> {
    None
}

#[cfg(any(windows, fumefeat_check_windows))]
pub fn set_dll_directory(dir: &std::path::Path) {
    let w = win::wide(&dir.to_string_lossy());
    unsafe {
        win::SetDllDirectoryW(w.as_ptr());
    }
}

#[cfg(not(any(windows, fumefeat_check_windows)))]
pub fn set_dll_directory(_dir: &std::path::Path) {}

pub fn animations_enabled() -> bool {
    #[cfg(any(windows, fumefeat_check_windows))]
    {
        let mut on = 1i32;
        unsafe { win::SystemParametersInfoW(win::SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        on != 0
    }
    #[cfg(not(any(windows, fumefeat_check_windows)))]
    true
}

pub const STEAM_CLIENT_DLL: &str = "steamclient64.dll";

pub fn fatal_error(text: &str) {
    #[cfg(any(windows, fumefeat_check_windows))]
    {
        let t = win::wide(text);
        let c = win::wide("FumeFeat");
        unsafe {
            win::MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), win::MB_OK | win::MB_ICONERROR);
        }
    }
    #[cfg(not(any(windows, fumefeat_check_windows)))]
    eprintln!("{}: {text}", tr!("Error", "Errore"));
}
