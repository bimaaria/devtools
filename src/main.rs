#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod codec;
mod icon;
mod screenshot;
mod theme;

use codec::{
    convert_file_bytes, convert_text, format_byte_size, CodecOptions, ConversionResult, Mode,
    Variant,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use screenshot::ScreenshotController;
use std::fs;
use std::time::{Duration, Instant};
use theme::{apply_theme, Palette, ThemeMode};

const SAMPLE_PLAIN_TEXT: &str = "Hello from Devtools!\nOffline encoding keeps your data private on your own computer.";
const SAMPLE_BASE64_TEXT: &str = "SGVsbG8gZnJvbSBEZXZ0b29scyEKT2ZmbGluZSBlbmNvZGluZyBrZWVwcyB5b3VyIGRhdGEgcHJpdmF0ZSBvbiB5b3VyIG93biBjb21wdXRlci4=";
const INLINE_TEXT_FILE_LIMIT: usize = 256 * 1024;

struct AttachedFile {
    name: String,
    bytes: Vec<u8>,
}

struct Base64App {
    mode: Mode,
    options: CodecOptions,
    theme_mode: ThemeMode,
    input_text: String,
    attached_file: Option<AttachedFile>,
    result: ConversionResult,
    dirty: bool,
    status_message: String,
    copied_until: Option<Instant>,
    clipboard: Option<arboard::Clipboard>,
    screenshot: ScreenshotController,
}

impl Base64App {
    fn new(screenshot: ScreenshotController) -> Self {
        Self {
            mode: Mode::Encode,
            options: CodecOptions::default(),
            theme_mode: ThemeMode::Light,
            input_text: String::new(),
            attached_file: None,
            result: ConversionResult::Empty,
            dirty: false,
            status_message: "Ready".to_string(),
            copied_until: None,
            clipboard: None,
            screenshot,
        }
    }

    fn ensure_clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }

    fn recompute_if_needed(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;

        if self.mode == Mode::Encode {
            if let Some(file) = &self.attached_file {
                self.result = convert_file_bytes(&file.bytes, self.options);
                if let ConversionResult::Text(out) = &self.result {
                    self.status_message = format!(
                        "Encoded {} ({}) -> {} chars",
                        file.name,
                        format_byte_size(file.bytes.len()),
                        out.chars().count()
                    );
                }
                return;
            }
        }

        self.result = convert_text(&self.input_text, self.mode, self.options);
        match &self.result {
            ConversionResult::Empty => {
                self.status_message = "Ready".to_string();
            }
            ConversionResult::Text(out) => match self.mode {
                Mode::Encode => {
                    self.status_message = format!(
                        "Encoded {} -> {} Base64 chars",
                        format_byte_size(self.input_text.len()),
                        out.chars().count()
                    );
                }
                Mode::Decode => {
                    self.status_message = format!(
                        "Decoded {} chars -> {}",
                        self.input_text.chars().count(),
                        format_byte_size(out.len())
                    );
                }
            },
            ConversionResult::Binary { bytes, .. } => {
                self.status_message = format!(
                    "Decoded {} of binary data (ready to save)",
                    format_byte_size(bytes.len())
                );
            }
            ConversionResult::Error(_) => {
                self.status_message = "Could not decode Base64 input".to_string();
            }
        }
    }

    fn set_mode(&mut self, next: Mode) {
        if self.mode != next {
            self.mode = next;
            if next == Mode::Decode {
                self.attached_file = None;
            }
            self.dirty = true;
        }
    }

    fn swap_direction(&mut self) {
        let next_input = match &self.result {
            ConversionResult::Text(text) => Some(text.clone()),
            _ => None,
        };

        self.mode = match self.mode {
            Mode::Encode => Mode::Decode,
            Mode::Decode => Mode::Encode,
        };
        self.attached_file = None;

        if let Some(text) = next_input {
            self.input_text = text;
        }
        self.dirty = true;
    }

    fn load_file_from_path(&mut self, path: &std::path::Path) {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());

        match fs::read(path) {
            Ok(bytes) => {
                if self.mode == Mode::Encode {
                    if bytes.len() <= INLINE_TEXT_FILE_LIMIT {
                        if let Ok(text) = String::from_utf8(bytes.clone()) {
                            self.attached_file = None;
                            self.input_text = text;
                            self.dirty = true;
                            self.status_message =
                                format!("Loaded {} ({})", file_name, format_byte_size(bytes.len()));
                            return;
                        }
                    }
                    self.input_text.clear();
                    self.attached_file = Some(AttachedFile {
                        name: file_name,
                        bytes,
                    });
                    self.dirty = true;
                } else {
                    match String::from_utf8(bytes) {
                        Ok(text) => {
                            self.attached_file = None;
                            self.input_text = text;
                            self.dirty = true;
                            self.status_message = format!("Loaded Base64 file {}", file_name);
                        }
                        Err(_) => {
                            self.status_message =
                                format!("{} is not a UTF-8 Base64 text file", file_name);
                        }
                    }
                }
            }
            Err(err) => {
                self.status_message = format!("Could not read {}: {}", file_name, err);
            }
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.load_file_from_path(&path);
        }
    }

    fn save_output_dialog(&mut self) {
        let default_name = match (&self.mode, &self.result) {
            (Mode::Encode, _) => "encoded.b64.txt",
            (Mode::Decode, ConversionResult::Binary { .. }) => "decoded.bin",
            (Mode::Decode, _) => "decoded.txt",
        };

        let bytes_to_save: Option<Vec<u8>> = match &self.result {
            ConversionResult::Text(text) => Some(text.as_bytes().to_vec()),
            ConversionResult::Binary { bytes, .. } => Some(bytes.clone()),
            _ => None,
        };

        let Some(data) = bytes_to_save else {
            return;
        };

        if let Some(path) = rfd::FileDialog::new().set_file_name(default_name).save_file() {
            match fs::write(&path, &data) {
                Ok(_) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "file".to_string());
                    self.status_message =
                        format!("Saved {} ({})", name, format_byte_size(data.len()));
                }
                Err(err) => {
                    self.status_message = format!("Could not save file: {}", err);
                }
            }
        }
    }

    fn copy_output(&mut self, ctx: &egui::Context) {
        let ConversionResult::Text(text) = &self.result else {
            return;
        };
        let text = text.clone();

        ctx.copy_text(text.clone());
        if let Some(clipboard) = self.ensure_clipboard() {
            let _ = clipboard.set_text(text);
        }

        self.copied_until = Some(Instant::now() + Duration::from_secs(2));
        self.status_message = "Copied output to clipboard".to_string();
    }

    fn paste_input(&mut self) {
        let pasted = self
            .ensure_clipboard()
            .and_then(|cb| cb.get_text().ok())
            .or_else(|| {
                self.clipboard = arboard::Clipboard::new().ok();
                self.clipboard.as_mut().and_then(|cb| cb.get_text().ok())
            });

        match pasted {
            Some(text) => {
                self.attached_file = None;
                self.input_text = text;
                self.dirty = true;
                self.status_message = "Pasted from clipboard".to_string();
            }
            None => {
                self.status_message = "Clipboard does not contain plain text".to_string();
            }
        }
    }

    fn load_sample(&mut self) {
        self.attached_file = None;
        self.input_text = match self.mode {
            Mode::Encode => SAMPLE_PLAIN_TEXT.to_string(),
            Mode::Decode => SAMPLE_BASE64_TEXT.to_string(),
        };
        self.dirty = true;
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped_path = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .and_then(|f| f.path.clone())
        });
        if let Some(path) = dropped_path {
            self.load_file_from_path(&path);
        }
    }

    fn render_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        Frame::new()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    draw_brand_badge(ui, p);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("Devtools")
                                .size(18.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new("Simple offline Base64 encoder & decoder")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let theme_label = match self.theme_mode {
                            ThemeMode::Light => "Dark Mode",
                            ThemeMode::Dark => "Light Mode",
                        };
                        if secondary_button(ui, theme_label, p, true).clicked() {
                            self.theme_mode = match self.theme_mode {
                                ThemeMode::Light => ThemeMode::Dark,
                                ThemeMode::Dark => ThemeMode::Light,
                            };
                        }

                        ui.add_space(6.0);

                        Frame::new()
                            .fill(p.surface_subtle)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::same(3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if segmented_pill(
                                        ui,
                                        "Decode",
                                        self.mode == Mode::Decode,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        self.set_mode(Mode::Decode);
                                    }
                                    if segmented_pill(
                                        ui,
                                        "Encode",
                                        self.mode == Mode::Encode,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        self.set_mode(Mode::Encode);
                                    }
                                });
                            });
                    });
                });
            });
    }

    fn render_options_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        Frame::new()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(30.0);
                    ui.label(
                        RichText::new("Variant")
                            .size(12.5)
                            .strong()
                            .color(p.text_secondary),
                    );

                    Frame::new()
                        .fill(p.surface_subtle)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if small_segment(
                                    ui,
                                    "Standard",
                                    self.options.variant == Variant::Standard,
                                    p,
                                )
                                .clicked()
                                {
                                    self.options.variant = Variant::Standard;
                                    self.dirty = true;
                                }
                                if small_segment(
                                    ui,
                                    "URL-Safe",
                                    self.options.variant == Variant::UrlSafe,
                                    p,
                                )
                                .clicked()
                                {
                                    self.options.variant = Variant::UrlSafe;
                                    self.dirty = true;
                                }
                            });
                        });

                    ui.add_space(10.0);

                    if ui
                        .checkbox(
                            &mut self.options.padding,
                            RichText::new("Padding (=)")
                                .size(13.0)
                                .color(p.text_primary),
                        )
                        .changed()
                    {
                        self.dirty = true;
                    }

                    if self.mode == Mode::Decode {
                        ui.add_space(6.0);
                        if ui
                            .checkbox(
                                &mut self.options.ignore_whitespace,
                                RichText::new("Ignore spaces & line breaks")
                                    .size(13.0)
                                    .color(p.text_primary),
                            )
                            .changed()
                        {
                            self.dirty = true;
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let has_text_output = matches!(self.result, ConversionResult::Text(_));
                        if secondary_button(ui, "Swap Input / Output", p, has_text_output).clicked()
                        {
                            self.swap_direction();
                        }
                    });
                });
            });
    }

    fn render_input_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let title = match self.mode {
            Mode::Encode => "Plain Text",
            Mode::Decode => "Base64 Input",
        };
        let hint = match self.mode {
            Mode::Encode => "Type or paste plain text to encode, or drop any local file here...",
            Mode::Decode => "Paste a Base64 string to decode, or drop a .txt / .b64 file here...",
        };
        let counter = if let Some(file) = &self.attached_file {
            format!("File · {}", format_byte_size(file.bytes.len()))
        } else {
            format!(
                "{} chars · {}",
                self.input_text.chars().count(),
                format_byte_size(self.input_text.len())
            )
        };

        Frame::new()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(title)
                                .size(14.5)
                                .strong()
                                .color(p.text_primary),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can_clear =
                                !self.input_text.is_empty() || self.attached_file.is_some();
                            if secondary_button(ui, "Clear", p, can_clear).clicked() {
                                self.input_text.clear();
                                self.attached_file = None;
                                self.dirty = true;
                            }
                            if secondary_button(ui, "Sample", p, true).clicked() {
                                self.load_sample();
                            }
                            if secondary_button(ui, "Open File", p, true).clicked() {
                                self.open_file_dialog();
                            }
                            if secondary_button(ui, "Paste", p, true).clicked() {
                                self.paste_input();
                            }
                        });
                    });

                    ui.add_space(8.0);

                    let editor_height = (ui.available_height() - 28.0).max(120.0);

                    if let Some(file) = &self.attached_file {
                        let file_name = file.name.clone();
                        let file_size = format_byte_size(file.bytes.len());
                        let mut remove_file = false;

                        Frame::new()
                            .fill(p.editor_bg)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_min_size(Vec2::new(
                                    (ui.available_width() - 32.0).max(80.0),
                                    (editor_height - 32.0).max(90.0),
                                ));
                                ui.vertical_centered(|ui| {
                                    ui.add_space(40.0);
                                    ui.label(
                                        RichText::new("Binary file loaded locally")
                                            .size(13.0)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(file_name)
                                            .size(16.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(file_size)
                                            .size(13.0)
                                            .color(p.text_secondary),
                                    );
                                    ui.add_space(12.0);
                                    if secondary_button(ui, "Remove File", p, true).clicked() {
                                        remove_file = true;
                                    }
                                });
                            });

                        if remove_file {
                            self.attached_file = None;
                            self.dirty = true;
                        }
                    } else {
                        Frame::new()
                            .fill(p.editor_bg)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ScrollArea::vertical()
                                    .id_salt("input_scroll")
                                    .max_height((editor_height - 22.0).max(100.0))
                                    .show(ui, |ui| {
                                        let edit = TextEdit::multiline(&mut self.input_text)
                                            .font(FontId::monospace(13.5))
                                            .frame(false)
                                            .hint_text(
                                                RichText::new(hint)
                                                    .color(p.text_muted)
                                                    .font(FontId::proportional(13.5)),
                                            )
                                            .desired_width(f32::INFINITY)
                                            .desired_rows(12);
                                        if ui.add_sized(
                                            Vec2::new(
                                                ui.available_width(),
                                                (editor_height - 26.0).max(100.0),
                                            ),
                                            edit,
                                        )
                                        .changed()
                                        {
                                            self.dirty = true;
                                        }
                                    });
                            });
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        stat_chip(ui, &counter, p);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new("Drag & drop supported")
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                    });
                });
            });
    }

    fn render_output_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let title = match self.mode {
            Mode::Encode => "Base64 Output",
            Mode::Decode => "Decoded Text",
        };
        let placeholder = match self.mode {
            Mode::Encode => "Encoded Base64 output will appear here automatically.",
            Mode::Decode => "Decoded plain text will appear here automatically.",
        };
        let counter = match &self.result {
            ConversionResult::Empty => "0 chars · 0 B".to_string(),
            ConversionResult::Text(text) => format!(
                "{} chars · {}",
                text.chars().count(),
                format_byte_size(text.len())
            ),
            ConversionResult::Binary { bytes, .. } => {
                format!("Binary · {}", format_byte_size(bytes.len()))
            }
            ConversionResult::Error(_) => "Invalid input".to_string(),
        };

        let copied_active = self
            .copied_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false);
        if copied_active {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let has_text = matches!(self.result, ConversionResult::Text(_));
        let has_saveable = matches!(
            self.result,
            ConversionResult::Text(_) | ConversionResult::Binary { .. }
        );

        let variant_tag = match (self.options.variant, self.options.padding) {
            (Variant::Standard, true) => "Standard · Padded",
            (Variant::Standard, false) => "Standard · Unpadded",
            (Variant::UrlSafe, true) => "URL-Safe · Padded",
            (Variant::UrlSafe, false) => "URL-Safe · Unpadded",
        };

        Frame::new()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(title)
                                .size(14.5)
                                .strong()
                                .color(p.text_primary),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_button(ui, "Save File", p, has_saveable).clicked() {
                                self.save_output_dialog();
                            }
                            let copy_label = if copied_active { "Copied!" } else { "Copy" };
                            if primary_button(ui, copy_label, p, has_text, copied_active).clicked()
                            {
                                self.copy_output(ctx);
                            }
                        });
                    });

                    ui.add_space(8.0);

                    let editor_height = (ui.available_height() - 28.0).max(120.0);
                    let available_width = ui.available_width();
                    match &self.result {
                        ConversionResult::Empty => {
                            Frame::new()
                                .fill(p.editor_bg)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_min_size(Vec2::new(
                                        (available_width - 20.0).max(80.0),
                                        (editor_height - 26.0).max(100.0),
                                    ));
                                    ui.label(
                                        RichText::new(placeholder)
                                            .size(13.5)
                                            .color(p.text_muted),
                                    );
                                });
                        }
                        ConversionResult::Text(text) => {
                            let mut preview = text.clone();
                            Frame::new()
                                .fill(p.editor_bg)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ScrollArea::vertical()
                                        .id_salt("output_scroll")
                                        .max_height((editor_height - 22.0).max(100.0))
                                        .show(ui, |ui| {
                                            let edit = TextEdit::multiline(&mut preview)
                                                .font(FontId::monospace(13.5))
                                                .frame(false)
                                                .interactive(true)
                                                .desired_width(f32::INFINITY);
                                            ui.add_sized(
                                                Vec2::new(
                                                    ui.available_width(),
                                                    (editor_height - 26.0).max(100.0),
                                                ),
                                                edit,
                                            );
                                        });
                                });
                        }
                        ConversionResult::Binary { bytes, hex_preview } => {
                            let byte_len = bytes.len();
                            let mut hex = hex_preview.clone();
                            Frame::new()
                                .fill(p.info_soft)
                                .stroke(Stroke::new(1.0_f32, p.info))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "Decoded {} of binary data (not UTF-8 text). Use Save File to export.",
                                                format_byte_size(byte_len)
                                            ))
                                            .size(13.0)
                                            .color(p.info),
                                        );
                                    });
                                });

                            ui.add_space(8.0);

                            let rem_height = (ui.available_height() - 28.0).max(90.0);
                            Frame::new()
                                .fill(p.editor_bg)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ScrollArea::vertical()
                                        .id_salt("binary_scroll")
                                        .max_height((rem_height - 22.0).max(80.0))
                                        .show(ui, |ui| {
                                            ui.add(
                                                TextEdit::multiline(&mut hex)
                                                    .font(FontId::monospace(12.5))
                                                    .frame(false)
                                                    .desired_width(f32::INFINITY),
                                            );
                                        });
                                });
                        }
                        ConversionResult::Error(message) => {
                            Frame::new()
                                .fill(p.error_soft)
                                .stroke(Stroke::new(1.0_f32, p.error))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_min_size(Vec2::new(
                                        (available_width - 28.0).max(80.0),
                                        (editor_height - 28.0).max(100.0),
                                    ));
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new("Invalid Base64 Input")
                                                .size(14.0)
                                                .strong()
                                                .color(p.error),
                                        );
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(message)
                                                .size(13.0)
                                                .color(p.text_primary),
                                        );
                                    });
                                });
                        }
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        stat_chip(ui, &counter, p);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(variant_tag)
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                    });
                });
            });
    }

    fn render_status_bar(&self, ui: &mut egui::Ui, p: &Palette) {
        Frame::new()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(14, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 4.0, p.success);
                    ui.label(
                        RichText::new("Offline · Runs locally on your device")
                            .size(12.0)
                            .color(p.text_secondary),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let status_color = match self.result {
                            ConversionResult::Error(_) => p.error,
                            _ => p.text_muted,
                        };
                        ui.label(
                            RichText::new(&self.status_message)
                                .size(12.0)
                                .color(status_color),
                        );
                    });
                });
            });
    }
}

impl eframe::App for Base64App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = apply_theme(ctx, self.theme_mode);
        self.handle_dropped_files(ctx);
        self.recompute_if_needed();

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.canvas_bg).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    self.render_header(ui, &p);
                    ui.add_space(10.0);
                    self.render_options_bar(ui, &p);
                    ui.add_space(12.0);

                    let status_height = 38.0;
                    let workspace_height = (ui.available_height() - status_height - 12.0).max(200.0);
                    let total_width = ui.available_width();

                    ui.allocate_ui(Vec2::new(total_width, workspace_height), |ui| {
                        if total_width >= 700.0 {
                            let gap = 12.0;
                            let col_width = ((total_width - gap) / 2.0).max(260.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                ui.allocate_ui(Vec2::new(col_width, workspace_height), |ui| {
                                    self.render_input_panel(ui, &p);
                                });
                                ui.allocate_ui(Vec2::new(col_width, workspace_height), |ui| {
                                    self.render_output_panel(ui, ctx, &p);
                                });
                            });
                        } else {
                            let gap = 12.0;
                            let row_height = ((workspace_height - gap) / 2.0).max(140.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = gap;
                                ui.allocate_ui(Vec2::new(total_width, row_height), |ui| {
                                    self.render_input_panel(ui, &p);
                                });
                                ui.allocate_ui(Vec2::new(total_width, row_height), |ui| {
                                    self.render_output_panel(ui, ctx, &p);
                                });
                            });
                        }
                    });

                    ui.add_space(12.0);
                    self.render_status_bar(ui, &p);
                });
            });

        self.screenshot.step(ctx);
    }
}

fn draw_brand_badge(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(9), p.accent);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "DT",
        FontId::monospace(15.5),
        p.on_accent,
    );
}

fn stat_chip(ui: &mut egui::Ui, text: &str, p: &Palette) {
    Frame::new()
        .fill(p.surface_subtle)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(p.text_muted));
        });
}

fn segmented_pill(ui: &mut egui::Ui, label: &str, selected: bool, p: &Palette) -> egui::Response {
    let fill = if selected {
        p.accent
    } else {
        Color32::TRANSPARENT
    };
    let text_color = if selected {
        p.on_accent
    } else {
        p.text_secondary
    };
    let button = egui::Button::new(RichText::new(label).size(13.5).strong().color(text_color))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(78.0, 30.0));
    ui.add(button)
}

fn small_segment(ui: &mut egui::Ui, label: &str, selected: bool, p: &Palette) -> egui::Response {
    let fill = if selected {
        p.card_bg
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, p.border_strong)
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
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(68.0, 24.0));
    ui.add(button)
}

fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    p: &Palette,
    enabled: bool,
    success_state: bool,
) -> egui::Response {
    let fill = if !enabled {
        p.surface_subtle
    } else if success_state {
        p.success
    } else {
        p.accent
    };
    let text_color = if enabled { p.on_accent } else { p.text_muted };
    let button = egui::Button::new(RichText::new(label).size(12.5).strong().color(text_color))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(64.0, 27.0));
    ui.add_enabled(enabled, button)
}

fn secondary_button(
    ui: &mut egui::Ui,
    label: &str,
    p: &Palette,
    enabled: bool,
) -> egui::Response {
    let text_color = if enabled {
        p.text_primary
    } else {
        p.text_muted
    };
    let button = egui::Button::new(RichText::new(label).size(12.5).color(text_color))
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 27.0));
    ui.add_enabled(enabled, button)
}

fn main() -> eframe::Result {
    let screenshot = ScreenshotController::from_args();
    let is_screenshot = screenshot.is_active();

    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("devtools")
        .with_title("Devtools")
        .with_icon(std::sync::Arc::new(icon::build_app_icon()))
        .with_inner_size([960.0, 620.0])
        .with_min_inner_size([640.0, 440.0]);

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[cfg(target_os = "macos")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = if is_screenshot {
        Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }))
    } else {
        None
    };

    #[cfg(not(target_os = "macos"))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let native_options = eframe::NativeOptions {
        viewport,
        event_loop_builder,
        ..Default::default()
    };

    eframe::run_native(
        "Devtools",
        native_options,
        Box::new(move |_cc| Ok(Box::new(Base64App::new(screenshot)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_plain_matches_sample_base64() {
        let encoded = convert_text(SAMPLE_PLAIN_TEXT, Mode::Encode, CodecOptions::default());
        assert_eq!(encoded, ConversionResult::Text(SAMPLE_BASE64_TEXT.to_string()));
    }
}
