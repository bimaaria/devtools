use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Stroke, TextStyle, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas_bg: Color32,
    pub card_bg: Color32,
    pub editor_bg: Color32,
    pub surface_subtle: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub error: Color32,
    pub error_soft: Color32,
    pub info: Color32,
    pub info_soft: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                canvas_bg: Color32::from_rgb(244, 246, 250),
                card_bg: Color32::from_rgb(255, 255, 255),
                editor_bg: Color32::from_rgb(250, 251, 253),
                surface_subtle: Color32::from_rgb(238, 242, 247),
                border: Color32::from_rgb(222, 228, 236),
                border_strong: Color32::from_rgb(198, 207, 220),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(71, 85, 105),
                text_muted: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgb(235, 243, 255),
                accent_text: Color32::from_rgb(29, 78, 216),
                on_accent: Color32::WHITE,
                success: Color32::from_rgb(21, 128, 61),
                error: Color32::from_rgb(185, 28, 28),
                error_soft: Color32::from_rgb(254, 242, 242),
                info: Color32::from_rgb(3, 105, 161),
                info_soft: Color32::from_rgb(240, 249, 255),
            },
            ThemeMode::Dark => Self {
                canvas_bg: Color32::from_rgb(15, 20, 29),
                card_bg: Color32::from_rgb(24, 31, 44),
                editor_bg: Color32::from_rgb(18, 24, 35),
                surface_subtle: Color32::from_rgb(33, 42, 58),
                border: Color32::from_rgb(46, 58, 79),
                border_strong: Color32::from_rgb(66, 82, 109),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(179, 192, 210),
                text_muted: Color32::from_rgb(138, 154, 178),
                accent: Color32::from_rgb(59, 130, 246),
                accent_soft: Color32::from_rgb(30, 48, 82),
                accent_text: Color32::from_rgb(147, 197, 253),
                on_accent: Color32::WHITE,
                success: Color32::from_rgb(74, 222, 128),
                error: Color32::from_rgb(248, 113, 113),
                error_soft: Color32::from_rgb(68, 25, 30),
                info: Color32::from_rgb(125, 211, 252),
                info_soft: Color32::from_rgb(20, 48, 68),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);

    let mut visuals = match mode {
        ThemeMode::Light => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };

    visuals.panel_fill = p.canvas_bg;
    visuals.window_fill = p.card_bg;
    visuals.extreme_bg_color = p.editor_bg;
    visuals.faint_bg_color = p.surface_subtle;
    visuals.override_text_color = Some(p.text_primary);
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.card_bg;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.surface_subtle;
    visuals.widgets.inactive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = p.border;
    visuals.widgets.hovered.weak_bg_fill = p.border;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.bg_fill = p.surface_subtle;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = Margin::same(16);
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(20.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.5));
    ctx.set_style(style);

    p
}
