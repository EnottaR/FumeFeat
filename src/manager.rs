use eframe::egui::{self, Color32, RichText};

use crate::i18n;
use crate::net::ImageCache;
use crate::schema::{self, AchievementDef};
use crate::steam::{Client, Event};
use crate::theme;

const ICON: f32 = 48.0;
const ROW_HEIGHT: f32 = 62.0;

fn protected_colors(dark: bool) -> (Color32, Color32) {
    if dark {
        (Color32::from_rgb(52, 22, 32), Color32::from_rgb(255, 150, 150))
    } else {
        (Color32::from_rgb(252, 226, 228), Color32::from_rgb(160, 20, 30))
    }
}

struct Achievement {
    def: AchievementDef,
    achieved: bool,
    checked: bool,
    unlock_time: Option<String>,
}

impl Achievement {
    fn protected(&self) -> bool {
        self.def.permission & 3 != 0
    }
    fn display_name(&self) -> &str {
        if self.def.name.starts_with('#') { &self.def.id } else { &self.def.name }
    }
    fn display_desc(&self) -> &str {
        if self.def.name.starts_with('#') { "" } else { &self.def.description }
    }
}

pub struct Manager {
    client: Client,
    app_id: u32,
    language: String,
    title: String,
    achievements: Vec<Achievement>,
    loading: bool,
    status: Status,
    search: String,
    only_locked: bool,
    only_unlocked: bool,
    message: Option<(String, String)>,
    images: ImageCache,
}

#[derive(Clone, Copy)]
enum Status {
    Loading,
    RequestFailed,
    StatsError(i32),
    SchemaFailed,
    Loaded,
}

fn translate_error(code: i32) -> String {
    match code {
        2 => tr!(
            "generic error: this usually means you do not own the game",
            "errore generico: di solito significa che non possiedi il gioco"
        ),
        other => tr!("code {other}", "codice {other}"),
    }
}

fn format_time(unix: u32) -> Option<String> {
    let dt = chrono::DateTime::from_timestamp(unix as i64, 0)?;
    Some(dt.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string())
}

impl Manager {
    pub fn new(cc: &eframe::CreationContext<'_>, client: Client, app_id: u32) -> Self {
        let language = client.current_game_language();
        let title = client.app_data(app_id, "name").unwrap_or_else(|| app_id.to_string());
        let mut m = Self {
            client,
            app_id,
            language,
            title,
            achievements: Vec::new(),
            loading: false,
            status: Status::Loading,
            search: String::new(),
            only_locked: false,
            only_unlocked: false,
            message: None,
            images: ImageCache::new(&cc.egui_ctx, 4, 64),
        };
        m.refresh();
        m
    }

    pub fn window_title(client: &Client, app_id: u32) -> String {
        match client.app_data(app_id, "name") {
            Some(n) => format!("FumeFeat | {n}"),
            None => format!("FumeFeat | {app_id}"),
        }
    }

    fn refresh(&mut self) {
        self.achievements.clear();
        let steam_id = self.client.steam_id();
        if !self.client.request_user_stats(steam_id) {
            self.status = Status::RequestFailed;
            self.message = Some((tr!("Error", "Errore"), self.status_text()));
            return;
        }
        self.status = Status::Loading;
        self.loading = true;
    }

    fn on_user_stats_received(&mut self, result: i32) {
        self.loading = false;
        if result != 1 {
            self.status = Status::StatsError(result);
            return;
        }
        let path = schema::schema_path(self.client.install_path(), self.app_id);
        let schema = match schema::load(&path, self.app_id, &self.language) {
            Ok(s) => s,
            Err(e) => {
                self.status = Status::SchemaFailed;
                self.message = Some((tr!("Error", "Errore"), e));
                return;
            }
        };

        self.achievements = schema
            .achievements
            .into_iter()
            .filter(|d| !d.id.is_empty())
            .filter_map(|def| {
                let (achieved, time) = self.client.achievement_and_unlock_time(&def.id)?;
                Some(Achievement {
                    unlock_time: if achieved && time > 0 { format_time(time) } else { None },
                    def,
                    achieved,
                    checked: achieved,
                })
            })
            .collect();

        self.status = Status::Loaded;
    }

    fn status_text(&self) -> String {
        match self.status {
            Status::Loading => tr!("Retrieving achievements…", "Recupero degli achievement…"),
            Status::RequestFailed => tr!("Could not request the achievements.", "Richiesta degli achievement non riuscita."),
            Status::StatsError(code) => {
                tr!("Error retrieving the achievements: {}", "Errore nel recupero degli achievement: {}", translate_error(code))
            }
            Status::SchemaFailed => tr!("Could not load the schema.", "Caricamento dello schema non riuscito."),
            Status::Loaded => tr!("Retrieved {} achievements.", "Recuperati {} achievement.", self.achievements.len()),
        }
    }

    fn pending_changes(&self) -> usize {
        self.achievements.iter().filter(|a| a.achieved != a.checked).count()
    }

    fn store(&mut self) {
        let mut achievements = 0;
        for a in self.achievements.iter().filter(|a| a.achieved != a.checked) {
            if !self.client.set_achievement(&a.def.id, a.checked) {
                self.message = Some((tr!("Error", "Errore"), tr!("Could not set {}, save cancelled.", "Errore nell'impostare {}, salvataggio annullato.", a.def.id)));
                self.refresh();
                return;
            }
            achievements += 1;
        }
        if !self.client.store_stats() {
            self.message = Some((tr!("Error", "Errore"), tr!("Error while saving to Steam.", "Errore durante il salvataggio su Steam.")));
            self.refresh();
            return;
        }
        self.message = Some((tr!("Done", "Fatto"), tr!("Saved {achievements} achievements.", "Salvati {achievements} achievement.")));
        self.refresh();
    }

    fn icon_url(&self, a: &Achievement) -> Option<String> {
        let icon = if a.checked || a.def.icon_locked.is_empty() { &a.def.icon_normal } else { &a.def.icon_locked };
        (!icon.is_empty())
            .then(|| format!("https://cdn.steamstatic.com/steamcommunity/public/images/apps/{}/{icon}", self.app_id))
    }

    fn visible_achievements(&self) -> Vec<usize> {
        let needle = self.search.to_lowercase();
        self.achievements
            .iter()
            .enumerate()
            .filter(|(_, a)| !(self.only_locked && a.checked) && !(self.only_unlocked && !a.checked))
            .filter(|(_, a)| {
                needle.is_empty()
                    || a.def.name.to_lowercase().contains(&needle)
                    || a.def.description.to_lowercase().contains(&needle)
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn achievements_list(&mut self, ui: &mut egui::Ui) {
        let enabled = !self.loading;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let visible = self.visible_achievements();
                if ui.button(tr!("Lock all", "Blocca tutti")).clicked() {
                    for &i in &visible {
                        let a = &mut self.achievements[i];
                        if !a.protected() {
                            a.checked = false;
                        }
                    }
                }
                if ui.button(tr!("Invert", "Inverti")).clicked() {
                    for &i in &visible {
                        let a = &mut self.achievements[i];
                        if !a.protected() {
                            a.checked = !a.checked;
                        }
                    }
                }
                if ui.button(tr!("Unlock all", "Sblocca tutti")).clicked() {
                    for &i in &visible {
                        let a = &mut self.achievements[i];
                        if !a.protected() {
                            a.checked = true;
                        }
                    }
                }
            });
            ui.separator();
            if ui.toggle_value(&mut self.only_locked, tr!("Locked only", "Solo bloccati")).changed() && self.only_locked {
                self.only_unlocked = false;
            }
            if ui.toggle_value(&mut self.only_unlocked, tr!("Unlocked only", "Solo sbloccati")).changed() && self.only_unlocked {
                self.only_locked = false;
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr!("Filter by name or description", "Filtra per nome o descrizione")).desired_width(f32::INFINITY).align(egui::Align2::LEFT_CENTER));
        });
        ui.separator();

        let visible = self.visible_achievements();
        if visible.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(if self.loading { tr!("Loading…", "Caricamento…") } else { tr!("No achievements to show.", "Nessun achievement da mostrare.") });
            });
            return;
        }

        self.images.drop_queued();
        let mut blocked_click = false;
        let (protected_bg, protected_fg) = protected_colors(ui.visuals().dark_mode);
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW_HEIGHT, visible.len(), |ui, range| {
            for &i in &visible[range] {
                let url = self.icon_url(&self.achievements[i]);
                let texture = url.and_then(|u| self.images.get(&u));
                let a = &mut self.achievements[i];
                let protected = a.protected();
                let changed = a.checked != a.achieved;

                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
                let painter = ui.painter_at(rect);
                if protected {
                    painter.rect_filled(rect, theme::RADIUS, protected_bg);
                } else if resp.hovered() || resp.has_focus() {
                    painter.rect_filled(rect, theme::RADIUS, ui.visuals().widgets.hovered.weak_bg_fill);
                } else if changed {
                    painter.rect_filled(rect, theme::RADIUS, ui.visuals().hyperlink_color.gamma_multiply(0.16));
                }

                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 4.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let mut checked = a.checked;
                let cb = child.add_enabled(enabled && !protected, egui::Checkbox::without_text(&mut checked));
                if cb.changed() {
                    a.checked = checked;
                }
                match texture {
                    Some(t) => {
                        child.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(ICON, ICON)).corner_radius(6));
                    }
                    None => {
                        let (r, _) = child.allocate_exact_size(egui::vec2(ICON, ICON), egui::Sense::hover());
                        child.painter().rect_filled(r, 6.0, child.visuals().widgets.inactive.bg_fill);
                    }
                }
                child.add_space(6.0);
                child.vertical(|ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(a.display_name()).font(theme::bold(15.0)).strong());
                        if a.def.hidden {
                            ui.label(RichText::new(tr!("hidden", "nascosto")).small().weak());
                        }
                        if protected {
                            ui.label(RichText::new(tr!("protected", "protetto")).small().color(protected_fg));
                        }
                        if changed {
                            ui.label(RichText::new(if a.checked { tr!("to unlock", "da sbloccare") } else { tr!("to lock", "da bloccare") }).small().color(ui.visuals().hyperlink_color));
                        }
                    });
                    ui.label(RichText::new(a.display_desc()).weak());
                });
                if let Some(t) = &a.unlock_time {
                    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(tr!("Unlocked {t}", "Sbloccato il {t}")).small().weak());
                    });
                }

                if resp.clicked() && enabled {
                    if protected {
                        blocked_click = true;
                    } else {
                        a.checked = !a.checked;
                    }
                }
                resp.on_hover_text(&a.def.id);
            }
        });
        if blocked_click {
            self.message = Some((
                tr!("Protected achievement", "Achievement protetto"),
                tr!(
                    "This achievement is protected and cannot be managed with FumeFeat.",
                    "Questo achievement è protetto e non può essere gestito con FumeFeat."
                ),
            ));
        }
    }
}

impl eframe::App for Manager {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        for ev in self.client.poll_events() {
            if let Event::UserStatsReceived { game_id, result } = ev
                && self.loading && (game_id & 0xFF_FFFF) as u32 == self.app_id {
                    self.on_user_stats_received(result);
                }
        }
        let pending_images = self.images.update(&ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(150));

        egui::Panel::top("toolbar").frame(theme::bar(ui)).show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::logo(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pending = self.pending_changes();
                    ui.add_enabled_ui(!self.loading, |ui| {
                        let label = if pending > 0 { tr!("Save to Steam ({pending})", "Salva su Steam ({pending})") } else { tr!("Save to Steam", "Salva su Steam") };
                        let save = egui::Button::new(RichText::new(label).font(theme::bold(14.0)).color(Color32::WHITE)).fill(theme::BLUE);
                        if ui.add(save).clicked() {
                            self.store();
                        }
                        if ui.button(tr!("Reload", "Ricarica")).clicked() {
                            self.refresh();
                        }
                    });
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&self.title).heading()).truncate()).on_hover_text(format!("App ID {}", self.app_id));
                    });
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(tr!("Achievements ({})", "Achievement ({})", self.achievements.len()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::switch(ui);
                    i18n::switch(ui);
                    ui.weak(format!("App ID {}", self.app_id));
                });
            });
        });

        egui::Panel::bottom("status").frame(theme::bar(ui)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.loading {
                    ui.spinner();
                }
                ui.label(self.status_text());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pending_images > 0 {
                        ui.label(tr!("Downloading {pending_images} icons…", "Download di {pending_images} icone…"));
                    }
                    let pending = self.pending_changes();
                    if pending > 0 {
                        ui.label(RichText::new(tr!("Unsaved changes: {pending}", "Modifiche non salvate: {pending}")).color(ui.visuals().warn_fg_color));
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| self.achievements_list(ui));

        if let Some((title, text)) = self.message.clone() {
            let modal = egui::Modal::new(egui::Id::unique("manager_msg")).show(&ctx, |ui| {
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
}
