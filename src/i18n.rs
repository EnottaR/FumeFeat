use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Color32};

use crate::settings;

const LANGUAGE_FILE: &str = "language.txt";

static ITALIAN: AtomicBool = AtomicBool::new(false);

pub fn italian() -> bool {
    ITALIAN.load(Ordering::Relaxed)
}

macro_rules! tr {
    ($en:literal, $it:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::italian() { format!($it $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}

pub fn load() {
    ITALIAN.store(settings::read(LANGUAGE_FILE).as_deref() == Some("it"), Ordering::Relaxed);
}

fn flag_pixel(italian: bool, x: usize, y: usize) -> Color32 {
    let (red, white) = (Color32::from_rgb(206, 43, 55), Color32::WHITE);
    if italian {
        return [Color32::from_rgb(0, 146, 70), white, red][x / 12];
    }
    let (dx, dy) = (x as f32 - 17.5, y as f32 - 11.5);
    let cross = dx.abs().min(dy.abs());
    let diagonal = (dx * 2.0 - dy * 3.0).abs().min((dx * 2.0 + dy * 3.0).abs()) / 13f32.sqrt();
    if cross < 2.5 {
        red
    } else if cross < 4.0 {
        white
    } else if diagonal < 1.0 {
        red
    } else if diagonal < 2.5 {
        white
    } else {
        Color32::from_rgb(1, 33, 105)
    }
}

fn flag(ctx: &egui::Context, italian: bool) -> egui::Image<'static> {
    let texture = crate::theme::texture(ctx, if italian { "flag-it" } else { "flag-en" }, || {
        egui::ColorImage::new([36, 24], (0..36 * 24).map(|i| flag_pixel(italian, i % 36, i / 36)).collect())
    });
    egui::Image::new(&texture).fit_to_exact_size(egui::vec2(18.0, 12.0))
}

pub fn switch(ui: &mut egui::Ui) -> bool {
    let before = italian();
    let mut it = before;
    let (eng, ita) = (flag(ui.ctx(), false), flag(ui.ctx(), true));
    let selected = if it { (ita.clone(), "ITA") } else { (eng.clone(), "ENG") };
    egui::ComboBox::from_id_salt("language").width(70.0).selected_text(selected).show_ui(ui, |ui| {
        ui.selectable_value(&mut it, false, (eng, "ENG"));
        ui.selectable_value(&mut it, true, (ita, "ITA"));
    });
    if it == before {
        return false;
    }
    ITALIAN.store(it, Ordering::Relaxed);
    settings::save(LANGUAGE_FILE, if it { "it" } else { "en" });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_first() {
        assert_eq!(tr!("{} games", "{} giochi", 3), "3 games");
        ITALIAN.store(true, Ordering::Relaxed);
        assert_eq!(tr!("{} games", "{} giochi", 3), "3 giochi");
        ITALIAN.store(false, Ordering::Relaxed);
    }
}
