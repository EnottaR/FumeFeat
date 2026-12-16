use std::collections::BTreeMap;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, pos2, vec2};

use crate::progress::Info;
use crate::theme;

const TOP_GAMES: usize = 10;
const BAR: f32 = 16.0;
const COLUMN: f32 = 24.0;

struct Summary<'a> {
    minutes: u64,
    completed: usize,
    unlocked: u64,
    total: u64,
    average: Option<u32>,
    played: Vec<(&'a str, u32)>,
    bands: [u32; 6],
    years: Vec<(i32, u32)>,
}

fn summary<'a>(games: &[(&'a str, &Info)]) -> Summary<'a> {
    let mut s = Summary { minutes: 0, completed: 0, unlocked: 0, total: 0, average: None, played: Vec::new(), bands: [0; 6], years: Vec::new() };
    let mut years = BTreeMap::new();
    let (mut started, mut percents) = (0, 0);
    for (name, info) in games {
        if let Some(minutes) = info.minutes.filter(|&m| m > 0) {
            s.minutes += u64::from(minutes);
            s.played.push((name, minutes));
        }
        if let (Some((unlocked, total)), Some(percent)) = (info.achievements, info.percent()) {
            s.unlocked += u64::from(unlocked);
            s.total += u64::from(total);
            s.completed += usize::from(info.completed());
            if unlocked > 0 {
                started += 1;
                percents += percent;
            }
            s.bands[if unlocked == 0 { 0 } else if info.completed() { 5 } else { percent as usize / 25 + 1 }] += 1;
        }
        for (&year, &n) in &info.years {
            *years.entry(year).or_default() += n;
        }
    }
    s.average = (started > 0).then(|| percents / started);
    s.played.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    if let (Some((&first, _)), Some((&last, _))) = (years.first_key_value(), years.last_key_value()) {
        s.years = (first..=last).map(|y| (y, years.get(&y).copied().unwrap_or(0))).collect();
    }
    s
}

fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(if crate::i18n::italian() { '.' } else { ',' });
        }
        out.push(c);
    }
    out
}

pub fn page(ui: &mut egui::Ui, games: &[(&str, &Info)]) {
    if games.is_empty() {
        ui.centered_and_justified(|ui| ui.label(tr!("Loading…", "Caricamento…")));
        return;
    }
    let s = summary(games);
    egui::ScrollArea::vertical().id_salt("stats").auto_shrink(false).show(ui, |ui| {
        ui.set_max_width((ui.available_width() - 12.0).min(1200.0));
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);

        card(ui, |ui| {
            ui.columns(4, |c| {
                let hours = tr!("{} hours", "{} ore", thousands(s.minutes / 60));
                figure(&mut c[0], hours, tr!("played", "giocate"));
                figure(&mut c[1], thousands(s.completed as u64), tr!("games completed", "giochi platinati"));
                figure(&mut c[2], thousands(s.unlocked), tr!("achievements of {}", "achievement su {}", thousands(s.total)));
                let average = s.average.map_or("–".into(), |a| format!("{a}%"));
                figure(&mut c[3], average, tr!("average, started games", "media dei giochi iniziati"));
            });
        });

        card(ui, |ui| {
            title(ui, tr!("Most played games", "Giochi più giocati"));
            bars(ui, &s.played[..s.played.len().min(TOP_GAMES)]);
        });

        let bands: Vec<_> = ["0%", "1–24%", "25–49%", "50–74%", "75–99%", "100%"].iter().zip(s.bands).map(|(l, n)| (l.to_string(), n)).collect();
        let years: Vec<_> = s.years.iter().map(|(y, n)| (y.to_string(), *n)).collect();
        let completion = |ui: &mut egui::Ui| {
            card(ui, |ui| {
                title(ui, tr!("Completion", "Completamento"));
                columns(ui, &bands, |n| tr!("{} games", "{} giochi", thousands(n)));
            });
        };
        let history = |ui: &mut egui::Ui| {
            card(ui, |ui| {
                title(ui, tr!("Achievements per year", "Achievement per anno"));
                columns(ui, &years, |n| tr!("{} achievements", "{} achievement", thousands(n)));
            });
        };
        if ui.available_width() > 720.0 {
            ui.columns(2, |c| {
                completion(&mut c[0]);
                history(&mut c[1]);
            });
        } else {
            completion(ui);
            history(ui);
        }
    });
}

fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(ui.visuals().window_fill).stroke(ui.visuals().window_stroke).corner_radius(12).inner_margin(18).show(ui, |ui| {
        ui.set_width(ui.available_width());
        content(ui);
    });
}

fn title(ui: &mut egui::Ui, title: String) {
    ui.label(RichText::new(title).font(theme::bold(16.0)).strong());
}

fn figure(ui: &mut egui::Ui, value: String, label: String) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add(egui::Label::new(RichText::new(value).font(theme::bold(26.0)).strong()).truncate());
    ui.weak(label);
}

fn no_data(ui: &mut egui::Ui) {
    ui.weak(tr!("No data yet.", "Ancora nessun dato."));
}

fn bars(ui: &mut egui::Ui, games: &[(&str, u32)]) {
    let Some(&(_, max)) = games.first() else { return no_data(ui) };
    ui.spacing_mut().item_spacing.y = 2.0;
    let names = (ui.available_width() * 0.35).min(300.0);
    for &(name, minutes) in games {
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
        let (text, accent) = (ui.visuals().text_color(), accent(ui, &resp));
        let mut job = egui::text::LayoutJob::simple_singleline(name.into(), FontId::proportional(14.0), text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(names - 16.0);
        let name_text = ui.painter().layout_job(job);
        ui.painter().galley(pos2(row.left(), row.center().y - name_text.size().y / 2.0), name_text, text);

        let hours = thousands(u64::from(minutes / 60));
        let length = ((row.width() - names - 60.0) * minutes as f32 / max as f32).max(2.0);
        let bar = Rect::from_min_size(pos2(row.left() + names, row.center().y - BAR / 2.0), vec2(length, BAR));
        ui.painter().rect_filled(bar, CornerRadius { ne: 4, se: 4, ..CornerRadius::ZERO }, accent);
        ui.painter().text(bar.right_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, format!("{hours} h"), FontId::proportional(13.0), text);
        resp.on_hover_text(format!("{name}\n{}", tr!("{hours} hours", "{hours} ore")));
    }
}

fn columns(ui: &mut egui::Ui, data: &[(String, u32)], describe: impl Fn(u64) -> String) {
    const HEIGHT: f32 = 190.0;
    let max = data.iter().map(|d| d.1).max().unwrap_or(0);
    if max == 0 {
        return no_data(ui);
    }
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    let (top, base) = (area.top() + 20.0, area.bottom() - 22.0);
    let slot = area.width() / data.len() as f32;
    ui.painter().hline(area.x_range(), base, ui.visuals().widgets.noninteractive.bg_stroke);
    for (i, (label, n)) in data.iter().enumerate() {
        let hit = Rect::from_x_y_ranges(area.left() + slot * i as f32..=area.left() + slot * (i + 1) as f32, area.y_range());
        let resp = ui.interact(hit, ui.scope_id().with(("column", i)), Sense::hover());
        let x = hit.center().x;
        let y = if *n == 0 { base } else { (base - (base - top) * *n as f32 / max as f32).min(base - 2.0) };
        let width = COLUMN.min(slot - 2.0);
        ui.painter().rect_filled(Rect::from_x_y_ranges(x - width / 2.0..=x + width / 2.0, y..=base), CornerRadius { nw: 4, ne: 4, ..CornerRadius::ZERO }, accent(ui, &resp));
        if *n > 0 && (slot >= 40.0 || *n == max) {
            ui.painter().text(pos2(x, y - 3.0), Align2::CENTER_BOTTOM, thousands(u64::from(*n)), FontId::proportional(12.0), ui.visuals().text_color());
        }
        let short = if slot < 36.0 && label.len() == 4 { format!("'{}", &label[2..]) } else { label.clone() };
        ui.painter().text(pos2(x, base + 6.0), Align2::CENTER_TOP, short, FontId::proportional(12.0), ui.visuals().weak_text_color());
        resp.on_hover_text(format!("{label}\n{}", describe(u64::from(*n))));
    }
}

fn accent(ui: &egui::Ui, resp: &egui::Response) -> Color32 {
    if resp.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().hyperlink_color }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals() {
        let info = |achievements, minutes, years: &[(i32, u32)]| Info { achievements, minutes: Some(minutes), years: years.iter().copied().collect() };
        let a = info(Some((10, 10)), 90, &[(2020, 10)]);
        let b = info(Some((1, 200)), 300, &[(2022, 1)]);
        let c = info(Some((0, 5)), 0, &[]);
        let d = info(None, 30, &[]);
        let s = summary(&[("a", &a), ("b", &b), ("c", &c), ("d", &d)]);
        assert_eq!((s.minutes, s.completed, s.unlocked, s.total, s.average), (420, 1, 11, 215, Some(50)));
        assert_eq!(s.bands, [1, 1, 0, 0, 0, 1]);
        assert_eq!(s.played, [("b", 300), ("a", 90), ("d", 30)]);
        assert_eq!(s.years, [(2020, 10), (2021, 0), (2022, 1)]);
        assert_eq!(thousands(1234567).len(), 9);
    }
}
