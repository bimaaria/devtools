use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Stroke, TextStyle, Visuals};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }
}

fn theme_config_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|dir| dir.join("devtools").join("theme.txt"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(xdg).join("devtools").join("theme.txt"));
        }
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join(".config").join("devtools").join("theme.txt"))
    }
}

pub fn load_saved_theme() -> ThemeMode {
    let Some(path) = theme_config_path() else {
        return ThemeMode::Light;
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| ThemeMode::from_str(&contents))
        .unwrap_or(ThemeMode::Light)
}

pub fn save_theme(mode: ThemeMode) {
    let Some(path) = theme_config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, mode.as_str());
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub sidebar_bg: Color32,
    pub canvas_bg: Color32,
    pub editor_bg: Color32,
    pub surface_subtle: Color32,
    pub surface_hover: Color32,
    pub hairline: Color32,
    pub control_border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub disabled_text: Color32,
    pub ink_fill: Color32,
    pub on_ink: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,
    pub focus_ring: Color32,
    pub success: Color32,
    pub on_success: Color32,
    pub error: Color32,
    pub error_soft: Color32,
    pub info: Color32,
    pub info_soft: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                sidebar_bg: Color32::from_rgb(239, 236, 230),
                canvas_bg: Color32::from_rgb(247, 245, 240),
                editor_bg: Color32::from_rgb(255, 253, 249),
                surface_subtle: Color32::from_rgb(232, 227, 217),
                surface_hover: Color32::from_rgb(221, 214, 201),
                hairline: Color32::from_rgb(213, 206, 194),
                control_border: Color32::from_rgb(126, 117, 105),
                text_primary: Color32::from_rgb(28, 25, 23),
                text_secondary: Color32::from_rgb(68, 64, 60),
                text_muted: Color32::from_rgb(87, 83, 78),
                disabled_text: Color32::from_rgb(107, 101, 93),
                ink_fill: Color32::from_rgb(28, 25, 23),
                on_ink: Color32::from_rgb(255, 253, 249),
                accent: Color32::from_rgb(180, 59, 15),
                accent_hover: Color32::from_rgb(154, 48, 10),
                accent_soft: Color32::from_rgb(249, 232, 223),
                accent_text: Color32::from_rgb(154, 48, 10),
                on_accent: Color32::WHITE,
                focus_ring: Color32::from_rgb(180, 59, 15),
                success: Color32::from_rgb(22, 101, 52),
                on_success: Color32::WHITE,
                error: Color32::from_rgb(153, 27, 27),
                error_soft: Color32::from_rgb(253, 240, 238),
                info: Color32::from_rgb(30, 78, 104),
                info_soft: Color32::from_rgb(234, 242, 246),
            },
            ThemeMode::Dark => Self {
                sidebar_bg: Color32::from_rgb(23, 21, 19),
                canvas_bg: Color32::from_rgb(30, 27, 24),
                editor_bg: Color32::from_rgb(20, 18, 16),
                surface_subtle: Color32::from_rgb(43, 38, 34),
                surface_hover: Color32::from_rgb(56, 50, 44),
                hairline: Color32::from_rgb(51, 46, 41),
                control_border: Color32::from_rgb(125, 116, 107),
                text_primary: Color32::from_rgb(245, 242, 235),
                text_secondary: Color32::from_rgb(214, 207, 197),
                text_muted: Color32::from_rgb(168, 160, 149),
                disabled_text: Color32::from_rgb(150, 142, 132),
                ink_fill: Color32::from_rgb(245, 242, 235),
                on_ink: Color32::from_rgb(20, 18, 16),
                accent: Color32::from_rgb(234, 106, 56),
                accent_hover: Color32::from_rgb(242, 125, 78),
                accent_soft: Color32::from_rgb(58, 35, 26),
                accent_text: Color32::from_rgb(253, 186, 153),
                on_accent: Color32::from_rgb(20, 18, 16),
                focus_ring: Color32::from_rgb(242, 125, 78),
                success: Color32::from_rgb(52, 211, 153),
                on_success: Color32::from_rgb(14, 26, 20),
                error: Color32::from_rgb(252, 165, 165),
                error_soft: Color32::from_rgb(59, 26, 26),
                info: Color32::from_rgb(147, 197, 253),
                info_soft: Color32::from_rgb(24, 41, 58),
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
    visuals.window_fill = p.editor_bg;
    visuals.extreme_bg_color = p.editor_bg;
    visuals.faint_bg_color = p.surface_subtle;
    visuals.override_text_color = Some(p.text_primary);
    visuals.hyperlink_color = p.accent_text;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.focus_ring);

    visuals.widgets.noninteractive.bg_fill = p.canvas_bg;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.hairline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.surface_subtle;
    visuals.widgets.inactive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.control_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, p.focus_ring);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = p.surface_subtle;
    visuals.widgets.open.bg_stroke = Stroke::new(1.5_f32, p.focus_ring);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = Margin::same(16);
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(24.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.5));
    ctx.set_style(style);

    p
}
