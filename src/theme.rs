use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Rect, Stroke, TextStyle, TextureHandle, Theme, Visuals,
    epaint::text::VariationCoords, vec2,
};

pub const LOGO: &[u8] = include_bytes!("../assets/logo.png");

pub const NAVY: Color32 = Color32::from_rgb(27, 41, 57);
pub const BLUE: Color32 = Color32::from_rgb(50, 77, 156);
pub const PLATINUM: Color32 = Color32::from_rgb(226, 234, 247);

pub const RADIUS: u8 = 8;

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, weight, family) in [("figtree", 450.0, FontFamily::Proportional), ("figtree-bold", 700.0, FontFamily::Name("bold".into()))] {
        let mut data = FontData::from_static(include_bytes!("../assets/Figtree.ttf"));
        data.tweak.coords = VariationCoords::new([(b"wght", weight)]);
        fonts.font_data.insert(name.into(), data.into());
        fonts.families.insert(family, std::iter::once(name.to_string()).chain(fallback.iter().cloned()).collect());
    }
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Heading, bold(20.0));
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 5.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.window_margin = Margin::same(20);
        s.spacing.menu_margin = Margin::same(8);
    });
    for theme in [Theme::Dark, Theme::Light] {
        ctx.set_visuals_of(theme, visuals(theme));
    }
}

fn visuals(theme: Theme) -> Visuals {
    let rgb = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    let dark = theme == Theme::Dark;
    let pick = |d: u32, l: u32| rgb(if dark { d } else { l });

    let mut v = theme.default_visuals();
    let (text, strong, border) = (pick(0xD5DCEB, 0x26324A), pick(0xFFFFFF, 0x1B2939), pick(0x2A3749, 0xCBD4E4));
    v.panel_fill = pick(0x0F141C, 0xF4F6FB);
    v.window_fill = pick(0x161D28, 0xFFFFFF);
    v.window_stroke = Stroke::new(1.0, border);
    v.extreme_bg_color = pick(0x0A0E14, 0xFFFFFF);
    v.faint_bg_color = pick(0x141B25, 0xEAEEF6);
    v.weak_text_color = Some(pick(0x8C9AB3, 0x57657F));
    v.hyperlink_color = pick(0x8EA6F0, 0x324D9C);
    v.warn_fg_color = pick(0xF0B35A, 0x8A4B00);
    v.error_fg_color = pick(0xFF8A8A, 0xB3202A);
    v.selection.bg_fill = BLUE;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(RADIUS);

    let w = &mut v.widgets;
    for (state, fill, fg, stroke) in [
        (&mut w.noninteractive, v.window_fill, text, border),
        (&mut w.inactive, pick(0x212C3B, 0xE9EDF6), text, border),
        (&mut w.hovered, pick(0x2D3B50, 0xDAE1F0), strong, v.hyperlink_color),
        (&mut w.active, pick(0x384963, 0xC9D3E8), strong, v.hyperlink_color),
        (&mut w.open, pick(0x2D3B50, 0xDAE1F0), strong, border),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke = Stroke::new(1.5, fg);
        state.bg_stroke = Stroke::new(1.0, stroke);
        state.corner_radius = CornerRadius::same(RADIUS);
        state.expansion = 0.0;
    }
    v
}

pub fn bar(ui: &egui::Ui) -> Frame {
    Frame::new().fill(ui.visuals().window_fill).inner_margin(Margin::symmetric(14, 8))
}

pub fn texture(ctx: &egui::Context, name: &'static str, image: impl FnOnce() -> ColorImage) -> TextureHandle {
    let id = egui::Id::unique(("texture", name));
    ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| {
        let texture = ctx.load_texture(name, image(), crate::net::SMOOTH);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    })
}

pub fn logo(ui: &mut egui::Ui) {
    let texture = texture(ui.ctx(), "logo", || crate::net::decode(LOGO, 64).expect("bundled logo"));
    ui.add(egui::Image::new(&texture).fit_to_exact_size(vec2(30.0, 30.0)));
}

pub fn scrim(ctx: &egui::Context) -> TextureHandle {
    texture(ctx, "scrim", || {
        let shade = |y: usize| Color32::from_rgba_unmultiplied(10, 15, 24, (235.0 * (y as f32 / 63.0).powf(1.2)) as u8);
        ColorImage::new([1, 64], (0..64).map(shade).collect())
    })
}

fn icon(ctx: &egui::Context, name: &'static str, inside: fn(f32, f32) -> bool) -> TextureHandle {
    const SIDE: usize = 48;
    const SAMPLES: usize = 4;
    texture(ctx, name, || {
        let coord = |i: usize| (i as f32 + 0.5) / (SIDE * SAMPLES) as f32 * 2.0 - 1.0;
        let pixel = |p: usize| {
            let (x, y) = (p % SIDE * SAMPLES, p / SIDE * SAMPLES);
            let hits = (0..SAMPLES * SAMPLES).filter(|s| inside(coord(x + s % SAMPLES), coord(y + s / SAMPLES))).count();
            Color32::from_white_alpha((hits * 255 / (SAMPLES * SAMPLES)) as u8)
        };
        ColorImage::new([SIDE, SIDE], (0..SIDE * SIDE).map(pixel).collect())
    })
}

fn star(ctx: &egui::Context) -> TextureHandle {
    icon(ctx, "star", |x, y| x.abs().powf(0.55) + y.abs().powf(0.55) <= 1.0)
}

fn sun(ctx: &egui::Context) -> TextureHandle {
    icon(ctx, "sun", |x, y| {
        let (r, step) = (x.hypot(y), std::f32::consts::FRAC_PI_4);
        let angle = y.atan2(x);
        let off_ray = r * (angle - (angle / step).round() * step).sin().abs();
        r < 0.46 || ((0.66..0.96).contains(&r) && off_ray < 0.085)
    })
}

fn moon(ctx: &egui::Context) -> TextureHandle {
    icon(ctx, "moon", |x, y| x.hypot(y) < 0.86 && (x - 0.42).hypot(y + 0.34) > 0.74)
}

#[derive(Clone)]
struct Reveal {
    old: TextureHandle,
    start: f64,
}

pub fn switch(ui: &mut egui::Ui) {
    const SECONDS: f64 = 0.5;
    let ctx = ui.ctx().clone();
    let (shot_id, reveal_id) = (egui::Id::unique("theme_shot"), egui::Id::unique("theme_reveal"));

    let shot = ctx.data_mut(|d| d.remove_temp::<std::sync::Arc<ColorImage>>(shot_id));
    if let Some(shot) = shot {
        crate::settings::toggle_theme(&ctx);
        let old = ctx.load_texture("theme_shot", shot, egui::TextureOptions::LINEAR);
        let start = ctx.input(|i| i.time);
        ctx.data_mut(|d| d.insert_temp(reveal_id, Reveal { old, start }));
    }

    let (image, hint) = match ctx.theme() {
        Theme::Light => (sun(&ctx), tr!("Switch to dark mode", "Passa alla modalità scura")),
        Theme::Dark => (moon(&ctx), tr!("Switch to light mode", "Passa alla modalità chiara")),
    };
    let button = ui.add(egui::Button::new("").min_size(vec2(36.0, 0.0))).on_hover_text(hint);
    let center = button.rect.center();
    let color = ui.style().interact(&button).fg_stroke.color;
    ui.painter().image(image.id(), Rect::from_center_size(center, vec2(18.0, 18.0)), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), color);

    let reveal = ctx.data(|d| d.get_temp::<Reveal>(reveal_id));
    if button.clicked() && reveal.is_none() {
        if crate::platform::animations_enabled() {
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                ctx2.data_mut(|d| d.insert_temp(shot_id, image));
                ctx2.request_repaint();
            });
        } else {
            crate::settings::toggle_theme(&ctx);
        }
    }
    if let Some(Reveal { old, start }) = reveal {
        let t = ((ctx.input(|i| i.time) - start) / SECONDS) as f32;
        if t >= 1.0 {
            ctx.data_mut(|d| d.remove::<Reveal>(reveal_id));
            return;
        }
        let window = ctx.viewport_rect();
        let reach = [window.left_top(), window.right_top(), window.left_bottom(), window.right_bottom()].iter().map(|c| c.distance(center)).fold(0.0, f32::max);
        let radius = reach * t * t * (3.0 - 2.0 * t);
        let layer = egui::LayerId::new(egui::Order::Debug, reveal_id);
        ctx.layer_painter(layer).add(outside_circle(old.id(), window, center, radius, reach));
        ctx.request_repaint();
    }
}

fn outside_circle(texture: egui::TextureId, window: Rect, center: egui::Pos2, radius: f32, reach: f32) -> egui::Mesh {
    const SIDES: u32 = 128;
    let mut mesh = egui::Mesh::with_texture(texture);
    let rings = [(radius, Color32::TRANSPARENT), (radius + 1.5, Color32::WHITE), (reach * 1.1 + 2.0, Color32::WHITE)];
    for (r, color) in rings {
        for i in 0..SIDES {
            let pos = center + r * egui::Vec2::angled(std::f32::consts::TAU * i as f32 / SIDES as f32);
            let uv = ((pos - window.min) / window.size()).to_pos2();
            mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
        }
    }
    for ring in 0..2 {
        for i in 0..SIDES {
            let (a, b) = (ring * SIDES + i, ring * SIDES + (i + 1) % SIDES);
            mesh.add_triangle(a, b, a + SIDES);
            mesh.add_triangle(b, b + SIDES, a + SIDES);
        }
    }
    mesh
}

pub fn platinum_badge(painter: &egui::Painter, anchor: Align2, pos: egui::Pos2) -> Rect {
    let text = painter.layout_no_wrap(tr!("Completed!", "Platinato!"), bold(12.0), NAVY);
    let rect = anchor.anchor_size(pos, vec2(text.size().x + 34.0, 22.0));
    painter.rect_filled(rect, 11.0, PLATINUM);
    let icon = Rect::from_center_size(rect.left_center() + vec2(15.0, 0.0), vec2(14.0, 14.0));
    painter.image(star(painter.ctx()).id(), icon, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), BLUE);
    painter.galley(egui::pos2(rect.left() + 25.0, rect.center().y - text.size().y / 2.0), text, NAVY);
    rect
}
