#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod kv;
mod manager;
mod net;
mod picker;
mod platform;
mod progress;
mod schema;
mod settings;
mod stats;
mod steam;
mod theme;

use eframe::egui;
use steam::{Client, InitFailure};

fn steam_not_running(e: &steam::InitError, family_share_hint: bool) -> String {
    let mut text = tr!(
        "Steam is not running. Start Steam and reopen this program.",
        "Steam non è in esecuzione. Avvia Steam e riapri questo programma."
    );
    if family_share_hint && e.failure == InitFailure::ConnectToGlobalUser {
        text.push_str(&tr!(
            "\n\nIf you have the game through Family Sharing, it may be locked \
             because the account sharing it is currently playing.",
            "\n\nSe hai il gioco tramite Condivisione familiare, potrebbe essere bloccato \
             perché l'account che lo condivide sta giocando.",
        ));
    }
    text.push_str(&format!("\n\n({})", e.message));
    text
}

fn running_from_steam_dir() -> bool {
    let (Some(steam), Ok(exe)) = (platform::steam_install_path(), std::env::current_exe()) else {
        return false;
    };
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    exe.parent().is_some_and(|dir| canon(dir) == canon(&steam))
}

fn options(title: &str, size: [f32; 2]) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(size)
            .with_min_inner_size([600.0, 400.0])
            .with_icon(eframe::icon_data::from_png_bytes(theme::LOGO).expect("bundled logo")),
        ..Default::default()
    }
}

fn main() {
    i18n::load();
    if running_from_steam_dir() {
        platform::fatal_error(&tr!(
            "This program cannot be started from the Steam folder.",
            "Questo programma non può essere avviato dalla cartella di Steam."
        ));
        return;
    }

    let arg = std::env::args().nth(1);
    let result = match arg {
        None => {
            let client = match Client::init(0) {
                Ok(c) => c,
                Err(e) => return platform::fatal_error(&steam_not_running(&e, false)),
            };
            eframe::run_native(
                "FumeFeat Picker",
                options(&picker::window_title(), [920.0, 720.0]),
                Box::new(|cc| {
                    settings::load_theme(&cc.egui_ctx);
                    Ok(Box::new(picker::Picker::new(cc, client)))
                }),
            )
        }
        Some(a) => {
            let Ok(app_id) = a.trim().parse::<u32>() else {
                return platform::fatal_error(&tr!(
                    "Could not read the application ID from the command line.",
                    "Impossibile leggere l'ID dell'applicazione dalla riga di comando."
                ));
            };
            let client = match Client::init(app_id) {
                Ok(c) => c,
                Err(e) => return platform::fatal_error(&steam_not_running(&e, true)),
            };
            let title = manager::Manager::window_title(&client, app_id);
            eframe::run_native(
                "FumeFeat",
                options(&title, [920.0, 720.0]),
                Box::new(move |cc| {
                    settings::load_theme(&cc.egui_ctx);
                    Ok(Box::new(manager::Manager::new(cc, client, app_id)))
                }),
            )
        }
    };
    if let Err(e) = result {
        platform::fatal_error(&tr!("Could not open the window: {e}", "Impossibile aprire la finestra: {e}"));
    }
}
