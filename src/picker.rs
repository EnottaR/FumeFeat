use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::Receiver;

use eframe::egui::{self, Key};

use crate::i18n;
use crate::net::{self, ImageCache};
use crate::progress;
use crate::schema;
use crate::settings;
use crate::stats;
use crate::steam::{Client, Event};
use crate::theme;

const VIEW_FILE: &str = "view.txt";
const ROW_HEIGHT: f32 = 56.0;
const CARD_MIN_WIDTH: f32 = 260.0;
const CARD_ASPECT: f32 = 460.0 / 215.0;
const CARD_GAP: f32 = 12.0;
const SELECTED_EDGE: egui::Color32 = egui::Color32::from_rgb(110, 141, 245);
const MAX_IMAGES: usize = 150;
const PROGRESS_WIDTH: f32 = 170.0;
const LOGO_SIZE: egui::Vec2 = egui::vec2(120.0, 45.0);
const CHECKS_PER_FRAME: usize = 400;

struct Game {
    id: u32,
    name: String,
    image_url: Option<Option<String>>,
    art: Option<Art>,
    info: Option<progress::Info>,
}

#[derive(Clone, Default)]
struct Art {
    cover: Option<String>,
    logo: Option<String>,
}

pub struct Picker {
    client: Client,
    language: String,
    games: HashMap<u32, Game>,
    to_check: Vec<(u32, bool)>,
    list_rx: Option<Receiver<net::GameListResult>>,
    info_rx: Option<Receiver<(u32, progress::Info)>>,
    info_missing: bool,
    filtered: Vec<u32>,
    dirty: bool,
    selected: Option<u32>,
    search: String,
    add_id: String,
    message: Option<(String, String)>,
    images: ImageCache,
    covers: ImageCache,
    logos: ImageCache,
    stats_page: bool,
    grid: bool,
    columns: usize,
}

pub fn window_title() -> String {
    tr!("FumeFeat – Choose a game", "FumeFeat – Scegli un gioco")
}

impl Picker {
    pub fn new(cc: &eframe::CreationContext<'_>, client: Client) -> Self {
        let language = client.current_game_language();
        let mut p = Self {
            client,
            language,
            games: HashMap::new(),
            to_check: Vec::new(),
            list_rx: None,
            info_rx: None,
            info_missing: false,
            filtered: Vec::new(),
            dirty: true,
            selected: None,
            search: String::new(),
            add_id: String::new(),
            message: None,
            images: ImageCache::new(&cc.egui_ctx, 4, 240),
            covers: ImageCache::new(&cc.egui_ctx, 4, 700),
            logos: ImageCache::new(&cc.egui_ctx, 2, 320),
            stats_page: false,
            grid: settings::read(VIEW_FILE).as_deref() == Some("grid"),
            columns: 1,
        };
        p.refresh(&cc.egui_ctx);
        p
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.games.clear();
        self.to_check.clear();
        self.dirty = true;
        self.list_rx = None;
        let appinfo = self.client.install_path().join("appcache").join("appinfo.vdf");
        match std::fs::read(appinfo).ok().and_then(|d| schema::app_ids(&d)) {
            Some(ids) if !ids.is_empty() => self.to_check = ids.into_iter().map(|id| (id, false)).collect(),
            _ => self.list_rx = Some(net::spawn_game_list_download(ctx.clone())),
        }
    }

    fn is_game(&self, id: u32) -> bool {
        let has_stats = self.client.app_data(id, "community_visible_stats").is_some_and(|v| v == "1")
            || schema::schema_path(self.client.install_path(), id).exists();
        has_stats && self.client.app_data(id, "type").is_some_and(|t| t.eq_ignore_ascii_case("game"))
    }

    fn busy(&self) -> bool {
        self.list_rx.is_some() || !self.to_check.is_empty()
    }

    fn add_game(&mut self, id: u32) {
        if self.games.contains_key(&id) || !self.client.is_subscribed_app(id) {
            return;
        }
        let name = self.client.app_data(id, "name").unwrap_or_else(|| format!("App {id}"));
        self.games.insert(id, Game { id, name, image_url: None, art: None, info: None });
        self.info_missing = true;
        self.dirty = true;
    }

    fn store_image(&self, id: u32, key: &str) -> Option<String> {
        let file = self.client.app_data(id, &format!("{key}/{}", self.language)).or_else(|| self.client.app_data(id, &format!("{key}/english")))?;
        Some(format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{id}/{file}"))
    }

    fn image_url(&self, id: u32) -> Option<String> {
        self.store_image(id, "small_capsule").or_else(|| {
            self.client
                .app_data(id, "logo")
                .map(|l| format!("https://cdn.steamstatic.com/steamcommunity/public/images/apps/{id}/{l}.jpg"))
        })
    }

    fn art(&self, id: u32) -> Art {
        let dir = self.client.install_path().join("appcache").join("librarycache").join(id.to_string());
        let logo = local_art(&dir, &["logo.png"]).or_else(|| self.store_image(id, "library_assets_full/library_logo/image"));
        let hero = || local_art(&dir, &["library_hero.jpg"]).or_else(|| self.store_image(id, "library_assets_full/library_hero/image"));
        let header = || local_art(&dir, &["library_header.jpg", "header.jpg"]).or_else(|| self.store_image(id, "header_image"));
        let cover = if logo.is_some() { hero().or_else(header) } else { header().or_else(hero) };
        Art { cover, logo }
    }

    fn rebuild_filter(&mut self) {
        let needle = self.search.to_lowercase();
        let mut list: Vec<&Game> = self
            .games
            .values()
            .filter(|g| needle.is_empty() || g.name.to_lowercase().contains(&needle))
            .collect();
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        self.filtered = list.into_iter().map(|g| g.id).collect();
        if self.busy() || self.selected.is_none_or(|s| !self.filtered.contains(&s)) {
            self.selected = self.filtered.first().copied();
        }
        self.dirty = false;
    }

    fn launch(&mut self, id: u32) {
        let result = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(id.to_string()).spawn());
        if let Err(e) = result {
            self.message = Some((tr!("Error", "Errore"), tr!("Could not start the manager for {id}: {e}", "Impossibile avviare il gestore per {id}: {e}")));
        }
    }

    fn on_add_game(&mut self) {
        let Ok(id) = self.add_id.trim().parse::<u32>() else {
            self.message = Some((tr!("Error", "Errore"), tr!("Enter a valid game ID.", "Inserisci un ID gioco valido.")));
            return;
        };
        if !self.client.is_subscribed_app(id) {
            self.message = Some((tr!("Error", "Errore"), tr!("You do not own this game.", "Non possiedi questo gioco.")));
            return;
        }
        self.list_rx = None;
        self.to_check.clear();
        self.games.clear();
        self.add_game(id);
        self.add_id.clear();
        self.dirty = true;
    }

    fn poll(&mut self, ctx: &egui::Context) {
        for ev in self.client.poll_events() {
            if let Event::AppDataChanged { app_id, result: true } = ev {
                let name = self.client.app_data(app_id, "name");
                if let Some(g) = self.games.get_mut(&app_id) {
                    if let Some(n) = name {
                        g.name = n;
                    }
                    g.image_url = None;
                    g.art = None;
                    self.dirty = true;
                }
            }
        }

        if let Some(rx) = &self.list_rx
            && let Ok(result) = rx.try_recv() {
                self.list_rx = None;
                match result {
                    Ok(list) => {
                        self.to_check = list.into_iter().rev().filter(|(_, kind)| kind == "normal").map(|(id, _)| (id, true)).collect();
                    }
                    Err(e) => {
                        self.add_game(480);
                        self.message = Some((tr!("Error", "Errore"), tr!("Could not download the game list:\n{e}", "Download dell'elenco giochi non riuscito:\n{e}")));
                    }
                }
            }

        if !self.to_check.is_empty() {
            for _ in 0..CHECKS_PER_FRAME {
                let Some((id, known)) = self.to_check.pop() else { break };
                if known || self.is_game(id) {
                    self.add_game(id);
                }
            }
            ctx.request_repaint();
        }

        if self.dirty {
            self.rebuild_filter();
        }

        if self.info_missing && !self.busy() {
            self.info_missing = false;
            let hidden = self.games.keys().filter(|id| !self.filtered.contains(id));
            let ids = self.filtered.iter().chain(hidden).copied().collect();
            self.info_rx = Some(progress::spawn(self.client.install_path().to_path_buf(), self.client.steam_id(), ids));
        }
        if let Some(rx) = &self.info_rx {
            for (id, info) in rx.try_iter() {
                if let Some(g) = self.games.get_mut(&id) {
                    g.info = Some(info);
                }
            }
        }
    }
}

fn local_art(dir: &Path, names: &[&str]) -> Option<String> {
    let subdirs = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir());
    let dirs: Vec<_> = std::iter::once(dir.to_path_buf()).chain(subdirs).collect();
    names
        .iter()
        .flat_map(|name| dirs.iter().map(move |d| d.join(name)))
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
}

fn crop(image: egui::Vec2, zoom: f32) -> egui::Rect {
    let ratio = image.x / image.y / CARD_ASPECT;
    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2((1.0 / ratio).min(1.0), ratio.min(1.0)) / zoom)
}

fn paint_progress(ui: &egui::Ui, rect: egui::Rect, info: &progress::Info, text_color: egui::Color32, bar_color: egui::Color32) {
    let painter = ui.painter();
    let small = egui::FontId::proportional(12.0);
    if info.completed() {
        theme::platinum_badge(painter, egui::Align2::RIGHT_CENTER, rect.right_center());
        return;
    }
    if let (Some((unlocked, total)), Some(percent)) = (info.achievements, info.percent()) {
        let label = format!("{unlocked}/{total} ({percent}%)");
        painter.text(rect.left_center(), egui::Align2::LEFT_BOTTOM, label, small.clone(), text_color);
        let bar = egui::Rect::from_min_size(rect.left_center() + egui::vec2(0.0, 5.0), egui::vec2(rect.width(), 6.0));
        painter.rect_filled(bar, 3.0, text_color.gamma_multiply(0.25));
        let done = egui::vec2(bar.width() * unlocked as f32 / total as f32, bar.height());
        painter.rect_filled(egui::Rect::from_min_size(bar.min, done), 3.0, bar_color);
    }
    if let Some(minutes) = info.minutes {
        let hours = format!("{:.1}", minutes as f32 / 60.0);
        let label = tr!("{} hours", "{} ore", if crate::i18n::italian() { hours.replace('.', ",") } else { hours });
        painter.text(rect.right_center(), egui::Align2::RIGHT_BOTTOM, label, small, text_color);
    }
}

fn name_galley(ui: &egui::Ui, name: &str, width: f32, color: egui::Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(name.to_string(), egui::TextFormat::simple(theme::bold(15.0), color));
    job.wrap = egui::text::TextWrapping { max_width: width.max(0.0), max_rows: 1, ..Default::default() };
    ui.painter().layout_job(job)
}

impl Picker {
    fn message_dialog(&mut self, ctx: &egui::Context) {
        if let Some((title, text)) = self.message.clone() {
            let modal = egui::Modal::new(egui::Id::unique("picker_msg")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.heading(title);
                ui.add_space(6.0);
                ui.label(text);
                ui.add_space(10.0);
                ui.button("OK").clicked()
            });
            if modal.inner || modal.should_close() {
                self.message = None;
            }
        }
    }

    fn list_row(&mut self, ui: &mut egui::Ui, id: u32) -> egui::Response {
        if self.games[&id].image_url.is_none() {
            let url = self.image_url(id);
            self.games.get_mut(&id).unwrap().image_url = Some(url);
        }
        let game = &self.games[&id];
        let texture = game.image_url.as_ref().and_then(Option::as_ref).and_then(|u| self.images.get(u));
        let selected = self.selected == Some(id);

        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
        let visuals = ui.style().interact_selectable(&resp, selected);
        if selected || resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(rect, theme::RADIUS, visuals.weak_bg_fill);
        }
        let logo_rect = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, (ROW_HEIGHT - LOGO_SIZE.y) / 2.0), LOGO_SIZE);
        match texture {
            Some(t) => {
                egui::Image::new(&t).fit_to_exact_size(LOGO_SIZE).corner_radius(4).paint_at(ui, logo_rect);
            }
            None => {
                ui.painter().rect_filled(logo_rect, 4.0, ui.visuals().widgets.inactive.bg_fill);
            }
        }
        let text_pos = egui::pos2(logo_rect.right() + 14.0, rect.center().y);
        let progress_rect = egui::Rect::from_min_max(egui::pos2(rect.right() - 14.0 - PROGRESS_WIDTH, rect.top()), egui::pos2(rect.right() - 14.0, rect.bottom()));
        let name = name_galley(ui, &game.name, progress_rect.left() - 12.0 - text_pos.x, visuals.text_color());
        ui.painter().galley(text_pos - egui::vec2(0.0, name.size().y), name, visuals.text_color());
        if let Some(info) = &game.info {
            paint_progress(ui, progress_rect, info, visuals.text_color(), if selected { visuals.text_color() } else { ui.visuals().hyperlink_color });
        }
        let weak = if selected { visuals.text_color() } else { ui.visuals().weak_text_color() };
        ui.painter().text(text_pos + egui::vec2(0.0, 2.0), egui::Align2::LEFT_TOP, format!("App ID {id}"), egui::FontId::proportional(12.0), weak);
        resp
    }

    fn grid_card(&mut self, ui: &mut egui::Ui, id: u32, size: egui::Vec2, shown: &mut HashSet<String>) -> egui::Response {
        if self.games[&id].art.is_none() {
            let art = self.art(id);
            self.games.get_mut(&id).unwrap().art = Some(art);
        }
        let game = &self.games[&id];
        let Art { cover, logo } = game.art.clone().unwrap_or_default();
        let texture = cover.as_ref().and_then(|u| self.covers.get(u));
        let logo_texture = logo.as_ref().and_then(|u| self.logos.get(u));
        shown.extend(cover.into_iter().chain(logo));
        let completed = game.info.as_ref().is_some_and(|i| i.completed());

        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
        let painter = ui.painter();
        painter.rect_filled(rect, theme::RADIUS, theme::NAVY);
        let white = |texture: &egui::TextureHandle, uv| {
            painter.add(egui::epaint::RectShape::filled(rect, theme::RADIUS, egui::Color32::WHITE).with_texture(texture.id(), uv));
        };
        if let Some(t) = &texture {
            white(t, crop(t.resolution_vec2(), 1.0 + 0.04 * hover));
        }
        white(&theme::scrim(ui.ctx()), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));

        let inner = rect.shrink(12.0);
        let mut name_width = inner.width();
        if !completed && let Some(percent) = game.info.as_ref().and_then(|i| i.percent()) {
            let percent = painter.layout_no_wrap(format!("{percent}%"), theme::bold(20.0), egui::Color32::WHITE);
            name_width -= percent.size().x + 12.0;
            painter.galley(inner.right_bottom() - percent.size() + egui::vec2(0.0, 2.0), percent, egui::Color32::WHITE);
        }
        let name = name_galley(ui, &game.name, name_width, egui::Color32::WHITE);
        let (name_pos, elided) = (inner.left_bottom() - egui::vec2(0.0, name.size().y), name.elided);
        painter.galley(name_pos, name, egui::Color32::WHITE);
        let mut above = name_pos - egui::vec2(0.0, 6.0);
        if completed {
            above.y = theme::platinum_badge(painter, egui::Align2::LEFT_BOTTOM, above).top() - 8.0;
        }
        if let Some(t) = &logo_texture {
            let full = t.resolution_vec2();
            let size = full * (inner.width() * 0.55 / full.x).min(size.y * 0.4 / full.y);
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(t.id(), egui::Align2::LEFT_BOTTOM.anchor_size(above, size), uv, egui::Color32::WHITE);
        }

        if self.selected == Some(id) || resp.has_focus() {
            painter.rect_stroke(rect, theme::RADIUS, egui::Stroke::new(3.0, SELECTED_EDGE), egui::StrokeKind::Inside);
        } else if completed {
            painter.rect_stroke(rect, theme::RADIUS, egui::Stroke::new(2.0, theme::PLATINUM), egui::StrokeKind::Inside);
        }
        if elided { resp.on_hover_text(&game.name) } else { resp }
    }
}

impl eframe::App for Picker {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        let pending_images = self.images.update(&ctx) + self.covers.update(&ctx) + self.logos.update(&ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(150));

        egui::Panel::top("toolbar").frame(theme::bar(ui)).show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::logo(ui);
                ui.heading("FumeFeat");
                ui.add_space(8.0);
                ui.selectable_value(&mut self.stats_page, false, tr!("Library", "Libreria"));
                ui.selectable_value(&mut self.stats_page, true, tr!("Statistics", "Statistiche"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::switch(ui);
                    if i18n::switch(ui) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title()));
                    }
                    if ui.add_enabled(!self.busy(), egui::Button::new(tr!("Refresh", "Aggiorna"))).clicked() {
                        self.add_id.clear();
                        self.refresh(&ctx);
                    }
                });
            });
            if self.stats_page {
                return;
            }
            ui.add_space(2.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let add = ui.button(tr!("Add", "Aggiungi")).clicked();
                let resp = ui.add(egui::TextEdit::singleline(&mut self.add_id).hint_text(tr!("Game ID", "ID gioco")).desired_width(80.0).align(egui::Align2::LEFT_CENTER));
                if add || resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.on_add_game();
                }
                let before = self.grid;
                ui.selectable_value(&mut self.grid, true, tr!("Grid", "Griglia"));
                ui.selectable_value(&mut self.grid, false, tr!("List", "Lista"));
                if self.grid != before {
                    settings::save(VIEW_FILE, if self.grid { "grid" } else { "list" });
                }
                let resp = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr!("Search by name", "Cerca per nome")).desired_width(f32::INFINITY).align(egui::Align2::LEFT_CENTER));
                if resp.changed() {
                    self.dirty = true;
                }
            });
        });

        egui::Panel::bottom("status").frame(theme::bar(ui)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.busy() {
                    ui.spinner();
                    ui.label(if self.list_rx.is_some() {
                        tr!("Downloading the game list…", "Download dell'elenco giochi…")
                    } else {
                        tr!("Checking owned games…", "Verifica dei giochi posseduti…")
                    });
                    if !self.to_check.is_empty() {
                        ui.label(tr!("({} left to check)", "({} da verificare)", self.to_check.len()));
                    }
                } else {
                    ui.label(tr!("{} games shown | {} in total", "{} giochi mostrati | {} in totale", self.filtered.len(), self.games.len()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(if pending_images > 0 {
                        tr!("Loading {pending_images} images…", "Caricamento di {pending_images} immagini…")
                    } else if self.stats_page {
                        String::new()
                    } else {
                        tr!("Double-click or Enter to manage achievements", "Doppio clic o Invio per gestire gli achievement")
                    });
                });
            });
        });

        if self.stats_page {
            let games: Vec<_> = self.games.values().filter_map(|g| Some((g.name.as_str(), g.info.as_ref()?))).collect();
            egui::CentralPanel::default().show(ui, |ui| stats::page(ui, &games));
            self.message_dialog(&ctx);
            return;
        }

        let pressed = |key| ctx.input(|i| i.key_pressed(key));
        let enter = pressed(Key::Enter);
        let mut scroll_to_selected = false;
        if !self.filtered.is_empty() && ctx.memory(|m| m.focused().is_none()) {
            let last = self.filtered.len() - 1;
            let pos = self.selected.and_then(|s| self.filtered.iter().position(|&x| x == s)).unwrap_or(0);
            let new = if pressed(Key::ArrowUp) {
                pos.checked_sub(self.columns).unwrap_or(pos)
            } else if pressed(Key::ArrowDown) {
                if pos / self.columns < last / self.columns { (pos + self.columns).min(last) } else { pos }
            } else if self.grid && pressed(Key::ArrowLeft) {
                pos.saturating_sub(1)
            } else if self.grid && pressed(Key::ArrowRight) {
                (pos + 1).min(last)
            } else {
                pos
            };
            if new != pos {
                self.selected = Some(self.filtered[new]);
                scroll_to_selected = true;
            }
        }
        if enter && ctx.memory(|m| m.focused().is_none())
            && let Some(id) = self.selected {
                self.launch(id);
            }

        egui::CentralPanel::default().show(ui, |ui| {
            if self.filtered.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(if self.busy() { tr!("Loading…", "Caricamento…") } else { tr!("No games to show.", "Nessun gioco da mostrare.") });
                });
                return;
            }
            self.images.drop_queued();
            self.covers.drop_queued();
            self.logos.drop_queued();
            if self.grid {
                ui.spacing_mut().item_spacing = egui::Vec2::splat(CARD_GAP);
            }
            let width = ui.available_width() - CARD_GAP;
            self.columns = if self.grid { (((width + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP)) as usize).max(1) } else { 1 };
            let card_width = (width + CARD_GAP) / self.columns as f32 - CARD_GAP;
            let card = egui::vec2(card_width, card_width / CARD_ASPECT);
            let row_height = if self.grid { card.y } else { ROW_HEIGHT };

            let scroll_id = egui::Id::unique(("picker_scroll", self.grid));
            let mut scroll = egui::ScrollArea::vertical().id_salt(self.grid).auto_shrink(false);
            if scroll_to_selected
                && let Some(pos) = self.selected.and_then(|s| self.filtered.iter().position(|&x| x == s)) {
                    let y = (pos / self.columns) as f32 * (row_height + ui.spacing().item_spacing.y);
                    let view = ui.available_height();
                    let current = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
                    if y < current || y + row_height > current + view {
                        scroll = scroll.vertical_scroll_offset((y - (view - row_height) / 2.0).max(0.0));
                    }
                }
            let mut shown = HashSet::new();
            let out = scroll.show_rows(ui, row_height, self.filtered.len().div_ceil(self.columns), |ui, rows| {
                ui.set_max_width(width);
                for row in rows {
                    ui.horizontal(|ui| {
                        for idx in row * self.columns..((row + 1) * self.columns).min(self.filtered.len()) {
                            let id = self.filtered[idx];
                            let resp = if self.grid { self.grid_card(ui, id, card, &mut shown) } else { self.list_row(ui, id) };
                            if resp.clicked() || resp.gained_focus() {
                                self.selected = Some(id);
                            }
                            if resp.double_clicked() || (resp.has_focus() && enter) {
                                self.launch(id);
                            }
                        }
                    });
                }
            });
            self.covers.trim(MAX_IMAGES, &shown);
            self.logos.trim(MAX_IMAGES, &shown);
            ui.ctx().data_mut(|d| d.insert_temp(scroll_id, out.state.clamped_offset().y));
        });

        self.message_dialog(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_fills_the_card() {
        for size in [egui::vec2(1920.0, 620.0), egui::vec2(460.0, 215.0), egui::vec2(600.0, 900.0)] {
            let uv = crop(size, 1.0);
            assert!(uv.min.x >= 0.0 && uv.min.y >= 0.0 && uv.max.x <= 1.0 && uv.max.y <= 1.0);
            assert!((uv.width() * size.x / (uv.height() * size.y) - CARD_ASPECT).abs() < 0.001);
        }
    }
}
