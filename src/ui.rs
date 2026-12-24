use crate::theme::{Palette, ThemeMode};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Key, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2,
};

fn keyboard_activated(ui: &egui::Ui, response: &egui::Response) -> bool {
    response.has_focus()
        && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space))
}

fn paint_focus_outline(painter: &egui::Painter, rect: Rect, radius: CornerRadius, p: &Palette) {
    painter.rect_stroke(
        rect.expand(1.5),
        radius,
        Stroke::new(2.0_f32, p.focus_ring),
        StrokeKind::Outside,
    );
}

fn apply_disabled_cursor(ui: &egui::Ui, response: &egui::Response) {
    if ui.rect_contains_pointer(response.rect) {
        ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
    }
}

pub fn draw_brand_badge(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), p.ink_fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "DT",
        FontId::monospace(13.5),
        p.on_ink,
    );
    let corner_mark = Rect::from_min_size(
        Pos2::new(rect.right() - 7.0, rect.top() + 3.0),
        Vec2::splat(4.0),
    );
    painter.rect_filled(corner_mark, CornerRadius::same(1), p.accent);
}

pub fn stat_tag(ui: &mut egui::Ui, text: &str, p: &Palette) {
    Frame::new()
        .fill(p.surface_subtle)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(p.text_muted));
        });
}

pub fn segmented_pill(ui: &mut egui::Ui, label: &str, selected: bool, p: &Palette) -> egui::Response {
    let fill = if selected {
        p.ink_fill
    } else {
        Color32::TRANSPARENT
    };
    let text_color = if selected { p.on_ink } else { p.text_secondary };
    let button = egui::Button::new(RichText::new(label).size(13.0).strong().color(text_color))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(72.0, 28.0));
    let response = ui.add(button);
    if response.has_focus() {
        paint_focus_outline(ui.painter(), response.rect, CornerRadius::same(4), p);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn small_segment(ui: &mut egui::Ui, label: &str, selected: bool, p: &Palette) -> egui::Response {
    let fill = if selected {
        p.editor_bg
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, p.control_border)
    } else {
        Stroke::NONE
    };
    let text_color = if selected {
        p.text_primary
    } else {
        p.text_muted
    };
    let button = egui::Button::new(RichText::new(label).size(12.5).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(66.0, 24.0));
    let response = ui.add(button);
    if response.has_focus() {
        paint_focus_outline(ui.painter(), response.rect, CornerRadius::same(4), p);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    p: &Palette,
    enabled: bool,
    success_state: bool,
) -> egui::Response {
    if !enabled {
        let button = egui::Button::new(
            RichText::new(label).size(12.5).color(p.disabled_text),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(66.0, 28.0));
        let response = ui.add_enabled(false, button);
        apply_disabled_cursor(ui, &response);
        return response;
    }

    let fill = if success_state { p.success } else { p.accent };
    let text_color = if success_state {
        p.on_success
    } else {
        p.on_accent
    };
    let button = egui::Button::new(RichText::new(label).size(12.5).strong().color(text_color))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(66.0, 28.0));
    let response = ui.add(button);
    if response.hovered() && !success_state {
        ui.painter()
            .rect_filled(response.rect, CornerRadius::same(6), p.accent_hover);
        ui.painter().text(
            response.rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.5),
            p.on_accent,
        );
    }
    if response.has_focus() {
        paint_focus_outline(ui.painter(), response.rect, CornerRadius::same(6), p);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn secondary_button(
    ui: &mut egui::Ui,
    label: &str,
    p: &Palette,
    enabled: bool,
) -> egui::Response {
    if !enabled {
        let button = egui::Button::new(
            RichText::new(label).size(12.5).color(p.disabled_text),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 28.0));
        let response = ui.add_enabled(false, button);
        apply_disabled_cursor(ui, &response);
        return response;
    }

    let button = egui::Button::new(RichText::new(label).size(12.5).color(p.text_primary))
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.control_border))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 28.0));
    let response = ui.add(button);
    if response.has_focus() {
        paint_focus_outline(ui.painter(), response.rect, CornerRadius::same(6), p);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn subtle_action_button(
    ui: &mut egui::Ui,
    label: &str,
    p: &Palette,
    enabled: bool,
) -> egui::Response {
    if !enabled {
        let button = egui::Button::new(
            RichText::new(label).size(12.0).color(p.disabled_text),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(0.0, 26.0));
        let response = ui.add_enabled(false, button);
        apply_disabled_cursor(ui, &response);
        return response;
    }

    let button = egui::Button::new(RichText::new(label).size(12.0).color(p.text_secondary))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(0.0, 26.0));
    let response = ui.add(button);
    if response.has_focus() {
        paint_focus_outline(ui.painter(), response.rect, CornerRadius::same(5), p);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn theme_switch(ui: &mut egui::Ui, current: ThemeMode, p: &Palette) -> Option<ThemeMode> {
    let mut next = None;
    Frame::new()
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.control_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if theme_option_button(ui, ThemeMode::Dark, current == ThemeMode::Dark, p) {
                    next = Some(ThemeMode::Dark);
                }
                if theme_option_button(ui, ThemeMode::Light, current == ThemeMode::Light, p) {
                    next = Some(ThemeMode::Light);
                }
            });
        });
    next
}

fn theme_option_button(
    ui: &mut egui::Ui,
    option: ThemeMode,
    selected: bool,
    p: &Palette,
) -> bool {
    let label = match option {
        ThemeMode::Light => "Light",
        ThemeMode::Dark => "Dark",
    };
    let size = Vec2::new(62.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg = if selected {
            p.ink_fill
        } else if hovered {
            p.surface_hover
        } else {
            Color32::TRANSPARENT
        };
        let fg = if selected { p.on_ink } else { p.text_secondary };

        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(4), bg);

        let icon_center = Pos2::new(rect.left() + 14.0, rect.center().y);
        let moon_cutout = if selected {
            p.ink_fill
        } else if hovered {
            p.surface_hover
        } else {
            p.surface_subtle
        };
        match option {
            ThemeMode::Light => paint_sun_icon(painter, icon_center, fg),
            ThemeMode::Dark => paint_moon_icon(painter, icon_center, fg, moon_cutout),
        }

        painter.text(
            Pos2::new(rect.left() + 24.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.0),
            fg,
        );

        if response.has_focus() {
            paint_focus_outline(painter, rect, CornerRadius::same(4), p);
        }
    }

    let activated = response.clicked() || keyboard_activated(ui, &response);
    let tooltip = match option {
        ThemeMode::Light => "Light theme (Ctrl+Shift+T)",
        ThemeMode::Dark => "Dark theme (Ctrl+Shift+T)",
    };
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    activated
}

fn paint_sun_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    painter.circle_filled(center, 3.0, color);
    let ray_inner = 4.5_f32;
    let ray_outer = 6.2_f32;
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
        let dir = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [center + dir * ray_inner, center + dir * ray_outer],
            Stroke::new(1.2_f32, color),
        );
    }
}

fn paint_moon_icon(painter: &egui::Painter, center: Pos2, color: Color32, cutout: Color32) {
    painter.circle_filled(center, 5.2, color);
    let mask_color = if cutout == Color32::TRANSPARENT {
        Color32::from_rgba_unmultiplied(0, 0, 0, 0)
    } else {
        cutout
    };
    if mask_color.a() > 0 {
        painter.circle_filled(Pos2::new(center.x + 2.4, center.y - 1.6), 4.2, mask_color);
    } else {
        painter.circle_stroke(center, 4.8, Stroke::new(1.4_f32, color));
    }
}

pub fn sidebar_collapse_button(ui: &mut egui::Ui, collapsed: bool, p: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg = if hovered {
            p.surface_hover
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), bg);

        let icon = Rect::from_center_size(rect.center(), Vec2::new(14.0, 12.0));
        let stroke = Stroke::new(1.3_f32, p.text_secondary);
        painter.rect_stroke(icon, CornerRadius::same(2), stroke, StrokeKind::Inside);
        let split_x = if collapsed {
            icon.left() + 4.0
        } else {
            icon.left() + 5.5
        };
        painter.line_segment(
            [Pos2::new(split_x, icon.top() + 1.0), Pos2::new(split_x, icon.bottom() - 1.0)],
            stroke,
        );

        if response.has_focus() {
            paint_focus_outline(painter, rect, CornerRadius::same(5), p);
        }
    }

    let activated = response.clicked() || keyboard_activated(ui, &response);
    let tip = if collapsed {
        "Expand sidebar (Ctrl+B)"
    } else {
        "Collapse sidebar (Ctrl+B)"
    };
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tip);
    activated
}

pub fn sidebar_nav_item(
    ui: &mut egui::Ui,
    icon_tag: &str,
    title: &str,
    subtitle: &str,
    shortcut_hint: &str,
    selected: bool,
    collapsed: bool,
    p: &Palette,
) -> bool {
    let height = if collapsed { 44.0 } else { 50.0 };
    let desired_size = Vec2::new(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg_fill = if selected {
            p.accent_soft
        } else if hovered {
            p.surface_hover
        } else {
            Color32::TRANSPARENT
        };

        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(6), bg_fill);

        if selected {
            let marker = Rect::from_min_size(
                Pos2::new(rect.left(), rect.top() + 8.0),
                Vec2::new(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(marker, CornerRadius::same(2), p.accent);
        }

        if collapsed {
            let badge_rect = Rect::from_center_size(rect.center(), Vec2::splat(28.0));
            let badge_fill = if selected { p.accent } else { p.surface_subtle };
            let badge_fg = if selected {
                p.on_accent
            } else {
                p.text_primary
            };
            painter.rect_filled(badge_rect, CornerRadius::same(5), badge_fill);
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                icon_tag,
                FontId::monospace(12.0),
                badge_fg,
            );
        } else {
            let badge_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, rect.center().y - 13.0),
                Vec2::splat(26.0),
            );
            let badge_fill = if selected { p.accent } else { p.surface_subtle };
            let badge_fg = if selected {
                p.on_accent
            } else {
                p.text_primary
            };
            painter.rect_filled(badge_rect, CornerRadius::same(5), badge_fill);
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                icon_tag,
                FontId::monospace(11.5),
                badge_fg,
            );

            let text_left = badge_rect.right() + 10.0;
            let title_color = if selected {
                p.accent_text
            } else {
                p.text_primary
            };
            painter.text(
                Pos2::new(text_left, rect.center().y - 7.5),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(13.5),
                title_color,
            );
            painter.text(
                Pos2::new(text_left, rect.center().y + 8.0),
                Align2::LEFT_CENTER,
                subtitle,
                FontId::proportional(11.5),
                p.text_muted,
            );
            painter.text(
                Pos2::new(rect.right() - 8.0, rect.center().y - 7.5),
                Align2::RIGHT_CENTER,
                shortcut_hint,
                FontId::monospace(10.5),
                p.text_muted,
            );
        }

        if response.has_focus() {
            paint_focus_outline(painter, rect, CornerRadius::same(6), p);
        }
    }

    let activated = response.clicked() || keyboard_activated(ui, &response);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed {
        response.on_hover_text(format!("{} ({})", title, shortcut_hint));
    }
    activated
}

pub fn draw_semantic_status_icon(ui: &mut egui::Ui, is_error: bool, is_valid: bool, p: &Palette) {
    if !is_error && !is_valid {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    let painter = ui.painter();
    let c = rect.center();
    if is_error {
        let stroke = Stroke::new(1.6_f32, p.error);
        painter.line_segment(
            [Pos2::new(c.x - 3.5, c.y - 3.5), Pos2::new(c.x + 3.5, c.y + 3.5)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x + 3.5, c.y - 3.5), Pos2::new(c.x - 3.5, c.y + 3.5)],
            stroke,
        );
    } else {
        let stroke = Stroke::new(1.6_f32, p.success);
        painter.line_segment(
            [Pos2::new(c.x - 4.0, c.y + 0.2), Pos2::new(c.x - 1.2, c.y + 3.2)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x - 1.2, c.y + 3.2), Pos2::new(c.x + 4.2, c.y - 3.0)],
            stroke,
        );
    }
}
