use std::path::PathBuf;

use eframe::egui::{self, Theme};

const THEME_FILE: &str = "theme.txt";

fn path(file: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FumeFeat").join(file))
}

pub fn read(file: &str) -> Option<String> {
    Some(std::fs::read_to_string(path(file)?).ok()?.trim().to_string())
}

pub fn save(file: &str, value: &str) {
    if let Some(path) = path(file) {
        let _ = path.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(path, value);
    }
}

pub fn load_theme(ctx: &egui::Context) {
    crate::theme::apply(ctx);
    match read(THEME_FILE).as_deref() {
        Some("dark") => ctx.set_theme(Theme::Dark),
        Some("light") => ctx.set_theme(Theme::Light),
        _ => {}
    }
}

pub fn toggle_theme(ctx: &egui::Context) {
    let (theme, value) = match ctx.theme() {
        Theme::Dark => (Theme::Light, "light"),
        Theme::Light => (Theme::Dark, "dark"),
    };
    ctx.set_theme(theme);
    save(THEME_FILE, value);
}
