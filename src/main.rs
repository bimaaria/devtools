#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod codec;
mod icon;
mod json_tool;
#[cfg(feature = "screenshot-cli")]
mod screenshot;
mod theme;
mod ui;

use codec::{
    convert_file_bytes, convert_text, format_byte_size, CodecOptions, ConversionResult, Mode,
    Variant,
};
use eframe::egui::{
    self, Align, CornerRadius, CursorIcon, FontId, Frame, Key, Layout, Margin, RichText,
    ScrollArea, Stroke, TextEdit, Vec2,
};
use json_tool::{count_lines, process_json, JsonIndent, JsonMode, JsonOptions, JsonResult};
#[cfg(feature = "screenshot-cli")]
use screenshot::ScreenshotController;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use theme::{apply_theme, load_saved_theme, save_theme, Palette, ThemeMode};
use ui::{
    draw_brand_badge, draw_semantic_status_icon, primary_button, secondary_button, segmented_pill,
    sidebar_collapse_button, sidebar_nav_item, small_segment, stat_tag, subtle_action_button,
    theme_switch,
};

const SAMPLE_PLAIN_TEXT: &str =
    "Hello from Devtools!\nOffline encoding keeps your data private on your own computer.";
const SAMPLE_BASE64_TEXT: &str = "SGVsbG8gZnJvbSBEZXZ0b29scyEKT2ZmbGluZSBlbmNvZGluZyBrZWVwcyB5b3VyIGRhdGEgcHJpdmF0ZSBvbiB5b3VyIG93biBjb21wdXRlci4=";
const SAMPLE_JSON_TEXT: &str = r#"{"app":"Devtools","version":"0.2.0","offline":true,"tools":["Base64","JSON Formatter"],"settings":{"theme":"warm-studio","indent":2,"sortKeys":false},"metadata":{"notes":null,"localOnly":true}}"#;
const INLINE_TEXT_FILE_LIMIT: usize = 256 * 1024;
const MAX_BASE64_FILE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_JSON_FILE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTool {
    Base64,
    JsonFormatter,
}

impl ActiveTool {
    const ALL: &'static [ActiveTool] = &[ActiveTool::Base64, ActiveTool::JsonFormatter];

    fn icon_tag(self) -> &'static str {
        match self {
            ActiveTool::Base64 => "64",
            ActiveTool::JsonFormatter => "{}",
        }
    }

    fn title(self) -> &'static str {
        match self {
            ActiveTool::Base64 => "Base64",
            ActiveTool::JsonFormatter => "JSON Formatter",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            ActiveTool::Base64 => "Encode & decode",
            ActiveTool::JsonFormatter => "Format & validate",
        }
    }

    fn shortcut_hint(self) -> &'static str {
        match self {
            ActiveTool::Base64 => "^1",
            ActiveTool::JsonFormatter => "^2",
        }
    }
}

struct AttachedFile {
    name: String,
    bytes: Vec<u8>,
}

struct Base64State {
    mode: Mode,
    options: CodecOptions,
    input_text: String,
    attached_file: Option<AttachedFile>,
    result: ConversionResult,
    dirty: bool,
    status_message: String,
    copied_until: Option<Instant>,
}

impl Base64State {
    fn new() -> Self {
        Self {
            mode: Mode::Encode,
            options: CodecOptions::default(),
            input_text: String::new(),
            attached_file: None,
            result: ConversionResult::Empty,
            dirty: false,
            status_message: "Ready".to_string(),
            copied_until: None,
        }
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
                        "Encoded {} ({}) to {} chars",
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
                        "Encoded {} to {} Base64 chars",
                        format_byte_size(self.input_text.len()),
                        out.chars().count()
                    );
                }
                Mode::Decode => {
                    self.status_message = format!(
                        "Decoded {} chars to {}",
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

    fn load_file_from_path(&mut self, path: &Path) {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());

        match fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_BASE64_FILE_BYTES => {
                self.status_message = format!(
                    "{} is too large ({} max)",
                    file_name,
                    format_byte_size(MAX_BASE64_FILE_BYTES as usize)
                );
                return;
            }
            Err(err) => {
                self.status_message = format!("Could not read {}: {}", file_name, err);
                return;
            }
            Ok(_) => {}
        }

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

    fn load_sample(&mut self) {
        self.attached_file = None;
        self.input_text = match self.mode {
            Mode::Encode => SAMPLE_PLAIN_TEXT.to_string(),
            Mode::Decode => SAMPLE_BASE64_TEXT.to_string(),
        };
        self.dirty = true;
    }

    fn is_error(&self) -> bool {
        matches!(self.result, ConversionResult::Error(_))
    }

    fn is_valid(&self) -> bool {
        matches!(
            self.result,
            ConversionResult::Text(_) | ConversionResult::Binary { .. }
        )
    }
}

struct JsonFormatterState {
    mode: JsonMode,
    options: JsonOptions,
    input_text: String,
    result: JsonResult,
    dirty: bool,
    status_message: String,
    copied_until: Option<Instant>,
}

impl JsonFormatterState {
    fn new() -> Self {
        Self {
            mode: JsonMode::Format,
            options: JsonOptions::default(),
            input_text: String::new(),
            result: JsonResult::Empty,
            dirty: false,
            status_message: "Ready".to_string(),
            copied_until: None,
        }
    }

    fn recompute_if_needed(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;

        self.result = process_json(&self.input_text, self.mode, self.options);
        match &self.result {
            JsonResult::Empty => {
                self.status_message = "Ready".to_string();
            }
            JsonResult::Formatted { text, line_count } => match self.mode {
                JsonMode::Format => {
                    self.status_message = format!(
                        "Valid JSON, formatted to {} lines ({})",
                        line_count,
                        format_byte_size(text.len())
                    );
                }
                JsonMode::Minify => {
                    self.status_message = format!(
                        "Valid JSON, minified from {} to {}",
                        format_byte_size(self.input_text.len()),
                        format_byte_size(text.len())
                    );
                }
            },
            JsonResult::Error(err) => {
                self.status_message = format!(
                    "Invalid JSON at line {}, column {}",
                    err.line, err.column
                );
            }
        }
    }

    fn set_mode(&mut self, next: JsonMode) {
        if self.mode != next {
            self.mode = next;
            self.dirty = true;
        }
    }

    fn use_output_as_input(&mut self) {
        if let JsonResult::Formatted { text, .. } = &self.result {
            self.input_text = text.clone();
            self.dirty = true;
        }
    }

    fn load_file_from_path(&mut self, path: &Path) {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());

        match fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_JSON_FILE_BYTES => {
                self.status_message = format!(
                    "{} is too large ({} max)",
                    file_name,
                    format_byte_size(MAX_JSON_FILE_BYTES as usize)
                );
                return;
            }
            Err(err) => {
                self.status_message = format!("Could not read {}: {}", file_name, err);
                return;
            }
            Ok(_) => {}
        }

        match fs::read_to_string(path) {
            Ok(text) => {
                let len = text.len();
                self.input_text = text;
                self.dirty = true;
                self.status_message = format!("Loaded {} ({})", file_name, format_byte_size(len));
            }
            Err(err) => {
                self.status_message = format!("Could not read {}: {}", file_name, err);
            }
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON files", &["json", "geojson", "jsonc"])
            .add_filter("All files", &["*"])
            .pick_file()
        {
            self.load_file_from_path(&path);
        }
    }

    fn save_output_dialog(&mut self) {
        let JsonResult::Formatted { text, .. } = &self.result else {
            return;
        };
        let default_name = match self.mode {
            JsonMode::Format => "formatted.json",
            JsonMode::Minify => "minified.json",
        };
        let data = text.as_bytes().to_vec();

        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON files", &["json"])
            .set_file_name(default_name)
            .save_file()
        {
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

    fn load_sample(&mut self) {
        self.input_text = SAMPLE_JSON_TEXT.to_string();
        self.dirty = true;
    }

    fn is_error(&self) -> bool {
        matches!(self.result, JsonResult::Error(_))
    }

    fn is_valid(&self) -> bool {
        matches!(self.result, JsonResult::Formatted { .. })
    }
}

struct DevtoolsApp {
    active_tool: ActiveTool,
    theme_mode: ThemeMode,
    sidebar_collapsed: bool,
    base64: Base64State,
    json: JsonFormatterState,
    clipboard: Option<arboard::Clipboard>,
    #[cfg(feature = "screenshot-cli")]
    screenshot: ScreenshotController,
}

impl DevtoolsApp {
    fn new(
        active_tool: ActiveTool,
        theme_mode: ThemeMode,
        preload_sample: bool,
        #[cfg(feature = "screenshot-cli")] screenshot: ScreenshotController,
    ) -> Self {
        let mut base64 = Base64State::new();
        let mut json = JsonFormatterState::new();
        if preload_sample {
            match active_tool {
                ActiveTool::Base64 => base64.load_sample(),
                ActiveTool::JsonFormatter => json.load_sample(),
            }
        }
        Self {
            active_tool,
            theme_mode,
            sidebar_collapsed: false,
            base64,
            json,
            clipboard: None,
            #[cfg(feature = "screenshot-cli")]
            screenshot,
        }
    }

    fn set_theme(&mut self, next: ThemeMode) {
        if self.theme_mode != next {
            self.theme_mode = next;
            save_theme(next);
        }
    }

    fn ensure_clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }

    fn copy_to_clipboard(&mut self, ctx: &egui::Context, text: String) {
        ctx.copy_text(text.clone());
        if let Some(clipboard) = self.ensure_clipboard() {
            let _ = clipboard.set_text(text);
        }
    }

    fn read_clipboard_text(&mut self) -> Option<String> {
        self.ensure_clipboard()
            .and_then(|cb| cb.get_text().ok())
            .or_else(|| {
                self.clipboard = arboard::Clipboard::new().ok();
                self.clipboard.as_mut().and_then(|cb| cb.get_text().ok())
            })
    }

    fn paste_into_base64(&mut self) {
        match self.read_clipboard_text() {
            Some(text) => {
                self.base64.attached_file = None;
                self.base64.input_text = text;
                self.base64.dirty = true;
                self.base64.status_message = "Pasted from clipboard".to_string();
            }
            None => {
                self.base64.status_message = "Clipboard does not contain plain text".to_string();
            }
        }
    }

    fn paste_into_json(&mut self) {
        match self.read_clipboard_text() {
            Some(text) => {
                self.json.input_text = text;
                self.json.dirty = true;
                self.json.status_message = "Pasted from clipboard".to_string();
            }
            None => {
                self.json.status_message = "Clipboard does not contain plain text".to_string();
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut next_tool = None;
        let mut toggle_theme = false;
        let mut toggle_sidebar = false;

        ctx.input(|i| {
            if i.modifiers.command && !i.modifiers.shift && i.key_pressed(Key::Num1) {
                next_tool = Some(ActiveTool::Base64);
            }
            if i.modifiers.command && !i.modifiers.shift && i.key_pressed(Key::Num2) {
                next_tool = Some(ActiveTool::JsonFormatter);
            }
            if i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::T) {
                toggle_theme = true;
            }
            if i.modifiers.command && !i.modifiers.shift && i.key_pressed(Key::B) {
                toggle_sidebar = true;
            }
        });

        if let Some(tool) = next_tool {
            self.active_tool = tool;
        }
        if toggle_theme {
            self.set_theme(self.theme_mode.toggle());
        }
        if toggle_sidebar {
            self.sidebar_collapsed = !self.sidebar_collapsed;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped_path = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(path) = dropped_path {
            match self.active_tool {
                ActiveTool::Base64 => self.base64.load_file_from_path(&path),
                ActiveTool::JsonFormatter => self.json.load_file_from_path(&path),
            }
        }
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, p: &Palette) {
        let collapsed = self.sidebar_collapsed;
        let panel_width = if collapsed { 64.0 } else { 236.0 };

        let mut panel = egui::SidePanel::left("tools_sidebar")
            .frame(Frame::new().fill(p.sidebar_bg).inner_margin(Margin::symmetric(
                if collapsed { 10 } else { 14 },
                16,
            )));

        panel = if collapsed {
            panel.resizable(false).exact_width(panel_width)
        } else {
            panel
                .resizable(true)
                .default_width(panel_width)
                .min_width(204.0)
                .max_width(296.0)
        };

        panel.show(ctx, |ui| {
            ui.vertical(|ui| {
                if collapsed {
                    ui.vertical_centered(|ui| {
                        draw_brand_badge(ui, p);
                        ui.add_space(10.0);
                        if sidebar_collapse_button(ui, true, p) {
                            self.sidebar_collapsed = false;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        draw_brand_badge(ui, p);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(
                                RichText::new("Devtools")
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new("Local workbench")
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if sidebar_collapse_button(ui, false, p) {
                                self.sidebar_collapsed = true;
                            }
                        });
                    });
                }

                ui.add_space(14.0);
                draw_hairline(ui, p);
                ui.add_space(12.0);

                if !collapsed {
                    ui.label(
                        RichText::new("Tools")
                            .size(12.0)
                            .strong()
                            .color(p.text_muted),
                    );
                    ui.add_space(6.0);
                }

                for &tool in ActiveTool::ALL {
                    let selected = self.active_tool == tool;
                    if sidebar_nav_item(
                        ui,
                        tool.icon_tag(),
                        tool.title(),
                        tool.subtitle(),
                        tool.shortcut_hint(),
                        selected,
                        collapsed,
                        p,
                    ) {
                        self.active_tool = tool;
                    }
                    ui.add_space(4.0);
                }

                if !collapsed {
                    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                        ui.label(
                            RichText::new("Offline, runs locally on this device")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                        ui.add_space(8.0);
                        draw_hairline(ui, p);
                    });
                }
            });
        });
    }

    fn render_base64_tool(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        self.base64.recompute_if_needed();

        ui.vertical(|ui| {
            self.render_base64_header(ui, p);
            ui.add_space(12.0);
            draw_hairline(ui, p);
            ui.add_space(12.0);
            self.render_base64_options_strip(ui, p);
            ui.add_space(14.0);

            let footer_height = 34.0;
            let workspace_height = (ui.available_height() - footer_height - 12.0).max(200.0);
            let total_width = ui.available_width();

            ui.allocate_ui(Vec2::new(total_width, workspace_height), |ui| {
                if total_width >= 660.0 {
                    let gap = 20.0;
                    let col_width = ((total_width - gap) / 2.0).max(240.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui(Vec2::new(col_width, workspace_height), |ui| {
                            self.render_base64_input_pane(ui, p);
                        });
                        ui.allocate_ui(Vec2::new(col_width, workspace_height), |ui| {
                            self.render_base64_output_pane(ui, ctx, p);
                        });
                    });
                } else {
                    let gap = 16.0;
                    let row_height = ((workspace_height - gap) / 2.0).max(140.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = gap;
                        ui.allocate_ui(Vec2::new(total_width, row_height), |ui| {
                            self.render_base64_input_pane(ui, p);
                        });
                        ui.allocate_ui(Vec2::new(total_width, row_height), |ui| {
                            self.render_base64_output_pane(ui, ctx, p);
                        });
                    });
                }
            });

            ui.add_space(12.0);
            render_footer_strip(
                ui,
                &self.base64.status_message,
                self.base64.is_error(),
                self.base64.is_valid(),
                p,
            );
        });
    }

    fn render_base64_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut next_theme = None;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new("Base64 Encoder & Decoder")
                        .size(23.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Convert text or binary files between plain data and Base64.")
                        .size(13.0)
                        .color(p.text_muted),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(chosen) = theme_switch(ui, self.theme_mode, p) {
                    next_theme = Some(chosen);
                }

                ui.add_space(8.0);

                Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.control_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if segmented_pill(
                                ui,
                                "Decode",
                                self.base64.mode == Mode::Decode,
                                p,
                            )
                            .clicked()
                            {
                                self.base64.set_mode(Mode::Decode);
                            }
                            if segmented_pill(
                                ui,
                                "Encode",
                                self.base64.mode == Mode::Encode,
                                p,
                            )
                            .clicked()
                            {
                                self.base64.set_mode(Mode::Encode);
                            }
                        });
                    });
            });
        });

        if let Some(theme) = next_theme {
            self.set_theme(theme);
        }
    }

    fn render_base64_options_strip(&mut self, ui: &mut egui::Ui, p: &Palette) {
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
                .stroke(Stroke::new(1.0_f32, p.control_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if small_segment(
                            ui,
                            "Standard",
                            self.base64.options.variant == Variant::Standard,
                            p,
                        )
                        .clicked()
                        {
                            self.base64.options.variant = Variant::Standard;
                            self.base64.dirty = true;
                        }
                        if small_segment(
                            ui,
                            "URL-Safe",
                            self.base64.options.variant == Variant::UrlSafe,
                            p,
                        )
                        .clicked()
                        {
                            self.base64.options.variant = Variant::UrlSafe;
                            self.base64.dirty = true;
                        }
                    });
                });

            ui.add_space(10.0);

            if ui
                .checkbox(
                    &mut self.base64.options.padding,
                    RichText::new("Padding (=)")
                        .size(13.0)
                        .color(p.text_primary),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .changed()
            {
                self.base64.dirty = true;
            }

            if self.base64.mode == Mode::Decode {
                ui.add_space(8.0);
                if ui
                    .checkbox(
                        &mut self.base64.options.ignore_whitespace,
                        RichText::new("Ignore whitespace")
                            .size(13.0)
                            .color(p.text_primary),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .changed()
                {
                    self.base64.dirty = true;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let has_text_output = matches!(self.base64.result, ConversionResult::Text(_));
                if secondary_button(ui, "Swap Input / Output", p, has_text_output).clicked() {
                    self.base64.swap_direction();
                }
            });
        });
    }

    fn render_base64_input_pane(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let title = match self.base64.mode {
            Mode::Encode => "Plain Text",
            Mode::Decode => "Base64 Input",
        };
        let hint = match self.base64.mode {
            Mode::Encode => "Type or paste plain text, or drop any local file here...",
            Mode::Decode => "Paste a Base64 string, or drop a .txt / .b64 file here...",
        };
        let counter = if let Some(file) = &self.base64.attached_file {
            format!("File · {}", format_byte_size(file.bytes.len()))
        } else {
            format!(
                "{} chars · {}",
                self.base64.input_text.chars().count(),
                format_byte_size(self.base64.input_text.len())
            )
        };

        let mut paste_clicked = false;

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_clear =
                        !self.base64.input_text.is_empty() || self.base64.attached_file.is_some();
                    if subtle_action_button(ui, "Clear", p, can_clear).clicked() {
                        self.base64.input_text.clear();
                        self.base64.attached_file = None;
                        self.base64.dirty = true;
                    }
                    if subtle_action_button(ui, "Sample", p, true).clicked() {
                        self.base64.load_sample();
                    }
                    if subtle_action_button(ui, "Open File", p, true).clicked() {
                        self.base64.open_file_dialog();
                    }
                    if subtle_action_button(ui, "Paste", p, true).clicked() {
                        paste_clicked = true;
                    }
                });
            });

            ui.add_space(6.0);

            let editor_height = (ui.available_height() - 28.0).max(120.0);

            if let Some(file) = &self.base64.attached_file {
                let file_name = file.name.clone();
                let file_size = format_byte_size(file.bytes.len());
                let mut remove_file = false;

                Frame::new()
                    .fill(p.editor_bg)
                    .stroke(Stroke::new(1.0_f32, p.control_border))
                    .corner_radius(CornerRadius::same(4))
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
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(file_name)
                                    .size(15.5)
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
                    self.base64.attached_file = None;
                    self.base64.dirty = true;
                }
            } else {
                Frame::new()
                    .fill(p.editor_bg)
                    .stroke(Stroke::new(1.0_f32, p.control_border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("b64_input_scroll")
                            .max_height((editor_height - 26.0).max(100.0))
                            .show(ui, |ui| {
                                let edit = TextEdit::multiline(&mut self.base64.input_text)
                                    .font(FontId::monospace(13.5))
                                    .frame(false)
                                    .hint_text(
                                        RichText::new(hint)
                                            .color(p.text_muted)
                                            .font(FontId::proportional(13.0)),
                                    )
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(12);
                                if ui
                                    .add_sized(
                                        Vec2::new(
                                            ui.available_width(),
                                            (editor_height - 28.0).max(100.0),
                                        ),
                                        edit,
                                    )
                                    .changed()
                                {
                                    self.base64.dirty = true;
                                }
                            });
                    });
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                stat_tag(ui, &counter, p);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Drop any file to load")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });
        });

        if paste_clicked {
            self.paste_into_base64();
        }
    }

    fn render_base64_output_pane(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let title = match self.base64.mode {
            Mode::Encode => "Base64 Output",
            Mode::Decode => "Decoded Output",
        };
        let counter = match &self.base64.result {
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
            .base64
            .copied_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false);
        if copied_active {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let has_text = matches!(self.base64.result, ConversionResult::Text(_));
        let has_saveable = matches!(
            self.base64.result,
            ConversionResult::Text(_) | ConversionResult::Binary { .. }
        );

        let variant_tag = match (self.base64.options.variant, self.base64.options.padding) {
            (Variant::Standard, true) => "Standard · Padded",
            (Variant::Standard, false) => "Standard · Unpadded",
            (Variant::UrlSafe, true) => "URL-Safe · Padded",
            (Variant::UrlSafe, false) => "URL-Safe · Unpadded",
        };

        let mut copy_clicked = false;
        let mut empty_load_sample = false;
        let mut empty_paste = false;

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let copy_label = if copied_active { "Copied" } else { "Copy" };
                    if primary_button(ui, copy_label, p, has_text, copied_active).clicked() {
                        copy_clicked = true;
                    }
                    if secondary_button(ui, "Save File", p, has_saveable).clicked() {
                        self.base64.save_output_dialog();
                    }
                });
            });

            ui.add_space(6.0);

            let editor_height = (ui.available_height() - 28.0).max(120.0);
            let available_width = ui.available_width();

            match &self.base64.result {
                ConversionResult::Empty => {
                    let empty_heading = match self.base64.mode {
                        Mode::Encode => "Nothing to encode yet",
                        Mode::Decode => "Nothing to decode yet",
                    };
                    let empty_body = match self.base64.mode {
                        Mode::Encode => {
                            "Paste text, drop a local file on the left, or load a sample."
                        }
                        Mode::Decode => {
                            "Paste a Base64 string on the left or load a sample to decode."
                        }
                    };
                    Frame::new()
                        .fill(p.editor_bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(
                                (available_width - 32.0).max(80.0),
                                (editor_height - 34.0).max(100.0),
                            ));
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(empty_heading)
                                        .size(14.5)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(empty_body)
                                        .size(12.5)
                                        .color(p.text_muted),
                                );
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(((ui.available_width() - 208.0) * 0.5).max(0.0));
                                    if secondary_button(ui, "Load Sample", p, true).clicked() {
                                        empty_load_sample = true;
                                    }
                                    if secondary_button(ui, "Paste Input", p, true).clicked() {
                                        empty_paste = true;
                                    }
                                });
                            });
                        });
                }
                ConversionResult::Text(text) => {
                    let mut preview = text.as_str();
                    Frame::new()
                        .fill(p.editor_bg)
                        .stroke(Stroke::new(1.0_f32, p.control_border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("b64_output_scroll")
                                .max_height((editor_height - 26.0).max(100.0))
                                .show(ui, |ui| {
                                    let edit = TextEdit::multiline(&mut preview)
                                        .font(FontId::monospace(13.5))
                                        .frame(false)
                                        .interactive(true)
                                        .desired_width(f32::INFINITY);
                                    ui.add_sized(
                                        Vec2::new(
                                            ui.available_width(),
                                            (editor_height - 28.0).max(100.0),
                                        ),
                                        edit,
                                    );
                                });
                        });
                }
                ConversionResult::Binary { bytes, hex_preview } => {
                    let byte_len = bytes.len();
                    let mut hex = hex_preview.as_str();
                    Frame::new()
                        .fill(p.info_soft)
                        .stroke(Stroke::new(1.0_f32, p.info))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Decoded {} of binary data (not UTF-8 text). Use Save File to export.",
                                        format_byte_size(byte_len)
                                    ))
                                    .size(12.5)
                                    .color(p.info),
                                );
                            });
                        });

                    ui.add_space(8.0);

                    let rem_height = (ui.available_height() - 28.0).max(90.0);
                    Frame::new()
                        .fill(p.editor_bg)
                        .stroke(Stroke::new(1.0_f32, p.control_border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("b64_binary_scroll")
                                .max_height((rem_height - 26.0).max(80.0))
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
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(
                                (available_width - 28.0).max(80.0),
                                (editor_height - 30.0).max(100.0),
                            ));
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    draw_semantic_status_icon(ui, true, false, p);
                                    ui.label(
                                        RichText::new("Invalid Base64 Input")
                                            .size(14.0)
                                            .strong()
                                            .color(p.error),
                                    );
                                });
                                ui.add_space(6.0);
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
                stat_tag(ui, &counter, p);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(variant_tag).size(11.5).color(p.text_muted));
                });
            });
        });

        if copy_clicked {
            if let ConversionResult::Text(text) = &self.base64.result {
                let text = text.clone();
                self.copy_to_clipboard(ctx, text);
                self.base64.copied_until = Some(Instant::now() + Duration::from_secs(2));
                self.base64.status_message = "Copied output to clipboard".to_string();
            }
        }
        if empty_load_sample {
            self.base64.load_sample();
        }
        if empty_paste {
            self.paste_into_base64();
        }
    }

    fn render_json_tool(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        self.json.recompute_if_needed();

        ui.vertical(|ui| {
            self.render_json_header(ui, p);
            ui.add_space(12.0);
            draw_hairline(ui, p);
            ui.add_space(12.0);
            self.render_json_options_strip(ui, p);
            ui.add_space(14.0);

            let footer_height = 34.0;
            let workspace_height = (ui.available_height() - footer_height - 12.0).max(200.0);
            let total_width = ui.available_width();

            ui.allocate_ui(Vec2::new(total_width, workspace_height), |ui| {
                if total_width >= 660.0 {
                    let gap = 20.0;
                    let col_width = ((total_width - gap) / 2.0).max(240.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui(Vec2::new(col_width, workspace_height), |ui| {
                            self.render_json_input_pane(ui, p);
                        });
                        ui.allocate_ui(Vec2::new(col_width, workspace_height), |ui| {
                            self.render_json_output_pane(ui, ctx, p);
                        });
                    });
                } else {
                    let gap = 16.0;
                    let row_height = ((workspace_height - gap) / 2.0).max(140.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = gap;
                        ui.allocate_ui(Vec2::new(total_width, row_height), |ui| {
                            self.render_json_input_pane(ui, p);
                        });
                        ui.allocate_ui(Vec2::new(total_width, row_height), |ui| {
                            self.render_json_output_pane(ui, ctx, p);
                        });
                    });
                }
            });

            ui.add_space(12.0);
            render_footer_strip(
                ui,
                &self.json.status_message,
                self.json.is_error(),
                self.json.is_valid(),
                p,
            );
        });
    }

    fn render_json_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut next_theme = None;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new("JSON Formatter")
                        .size(23.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Format, minify, sort keys, and inspect syntax errors locally.")
                        .size(13.0)
                        .color(p.text_muted),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(chosen) = theme_switch(ui, self.theme_mode, p) {
                    next_theme = Some(chosen);
                }

                ui.add_space(8.0);

                Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.control_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if segmented_pill(
                                ui,
                                "Minify",
                                self.json.mode == JsonMode::Minify,
                                p,
                            )
                            .clicked()
                            {
                                self.json.set_mode(JsonMode::Minify);
                            }
                            if segmented_pill(
                                ui,
                                "Format",
                                self.json.mode == JsonMode::Format,
                                p,
                            )
                            .clicked()
                            {
                                self.json.set_mode(JsonMode::Format);
                            }
                        });
                    });
            });
        });

        if let Some(theme) = next_theme {
            self.set_theme(theme);
        }
    }

    fn render_json_options_strip(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.set_height(30.0);

            if self.json.mode == JsonMode::Format {
                ui.label(
                    RichText::new("Indent")
                        .size(12.5)
                        .strong()
                        .color(p.text_secondary),
                );

                Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.control_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for indent in [
                                JsonIndent::TwoSpaces,
                                JsonIndent::FourSpaces,
                                JsonIndent::Tab,
                            ] {
                                if small_segment(
                                    ui,
                                    indent.label(),
                                    self.json.options.indent == indent,
                                    p,
                                )
                                .clicked()
                                {
                                    self.json.options.indent = indent;
                                    self.json.dirty = true;
                                }
                            }
                        });
                    });

                ui.add_space(10.0);
            }

            if ui
                .checkbox(
                    &mut self.json.options.sort_keys,
                    RichText::new("Sort Keys")
                        .size(13.0)
                        .color(p.text_primary),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .changed()
            {
                self.json.dirty = true;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let has_formatted = matches!(self.json.result, JsonResult::Formatted { .. });
                if secondary_button(ui, "Use Output as Input", p, has_formatted).clicked() {
                    self.json.use_output_as_input();
                }
            });
        });
    }

    fn render_json_input_pane(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let counter = format!(
            "{} chars · {} · {} lines",
            self.json.input_text.chars().count(),
            format_byte_size(self.json.input_text.len()),
            count_lines(&self.json.input_text)
        );
        let mut paste_clicked = false;

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("JSON Input")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_clear = !self.json.input_text.is_empty();
                    if subtle_action_button(ui, "Clear", p, can_clear).clicked() {
                        self.json.input_text.clear();
                        self.json.dirty = true;
                    }
                    if subtle_action_button(ui, "Sample", p, true).clicked() {
                        self.json.load_sample();
                    }
                    if subtle_action_button(ui, "Open File", p, true).clicked() {
                        self.json.open_file_dialog();
                    }
                    if subtle_action_button(ui, "Paste", p, true).clicked() {
                        paste_clicked = true;
                    }
                });
            });

            ui.add_space(6.0);

            let editor_height = (ui.available_height() - 28.0).max(120.0);

            Frame::new()
                .fill(p.editor_bg)
                .stroke(Stroke::new(1.0_f32, p.control_border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("json_input_scroll")
                        .max_height((editor_height - 26.0).max(100.0))
                        .show(ui, |ui| {
                            let edit = TextEdit::multiline(&mut self.json.input_text)
                                .font(FontId::monospace(13.5))
                                .frame(false)
                                .hint_text(
                                    RichText::new(
                                        "Paste raw JSON here, or drop a .json file...",
                                    )
                                    .color(p.text_muted)
                                    .font(FontId::proportional(13.0)),
                                )
                                .desired_width(f32::INFINITY)
                                .desired_rows(12);
                            if ui
                                .add_sized(
                                    Vec2::new(
                                        ui.available_width(),
                                        (editor_height - 28.0).max(100.0),
                                    ),
                                    edit,
                                )
                                .changed()
                            {
                                self.json.dirty = true;
                            }
                        });
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                stat_tag(ui, &counter, p);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Drop a .json file to load")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });
        });

        if paste_clicked {
            self.paste_into_json();
        }
    }

    fn render_json_output_pane(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let title = match self.json.mode {
            JsonMode::Format => "Formatted JSON",
            JsonMode::Minify => "Minified JSON",
        };
        let counter = match &self.json.result {
            JsonResult::Empty => "0 chars · 0 B · 0 lines".to_string(),
            JsonResult::Formatted { text, line_count } => format!(
                "{} chars · {} · {} lines",
                text.chars().count(),
                format_byte_size(text.len()),
                line_count
            ),
            JsonResult::Error(_) => "Syntax error".to_string(),
        };

        let copied_active = self
            .json
            .copied_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false);
        if copied_active {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let has_output = matches!(self.json.result, JsonResult::Formatted { .. });
        let mode_tag = match &self.json.result {
            JsonResult::Formatted { .. } => {
                let base = match self.json.mode {
                    JsonMode::Format => format!("Valid JSON · {}", self.json.options.indent.label()),
                    JsonMode::Minify => "Valid JSON · Minified".to_string(),
                };
                if self.json.options.sort_keys {
                    format!("{} · Sorted", base)
                } else {
                    base
                }
            }
            JsonResult::Error(_) => "Invalid JSON".to_string(),
            JsonResult::Empty => match self.json.mode {
                JsonMode::Format => format!("Format · {}", self.json.options.indent.label()),
                JsonMode::Minify => "Minify".to_string(),
            },
        };

        let mut copy_clicked = false;
        let mut empty_load_sample = false;
        let mut empty_paste = false;

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let copy_label = if copied_active { "Copied" } else { "Copy" };
                    if primary_button(ui, copy_label, p, has_output, copied_active).clicked() {
                        copy_clicked = true;
                    }
                    if secondary_button(ui, "Save File", p, has_output).clicked() {
                        self.json.save_output_dialog();
                    }
                });
            });

            ui.add_space(6.0);

            let editor_height = (ui.available_height() - 28.0).max(120.0);
            let available_width = ui.available_width();

            match &self.json.result {
                JsonResult::Empty => {
                    Frame::new()
                        .fill(p.editor_bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(
                                (available_width - 32.0).max(80.0),
                                (editor_height - 34.0).max(100.0),
                            ));
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("No JSON loaded yet")
                                        .size(14.5)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Paste a payload, drop a .json file on the left, or try a sample.",
                                    )
                                    .size(12.5)
                                    .color(p.text_muted),
                                );
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(((ui.available_width() - 208.0) * 0.5).max(0.0));
                                    if secondary_button(ui, "Load Sample", p, true).clicked() {
                                        empty_load_sample = true;
                                    }
                                    if secondary_button(ui, "Paste JSON", p, true).clicked() {
                                        empty_paste = true;
                                    }
                                });
                            });
                        });
                }
                JsonResult::Formatted { text, .. } => {
                    let mut preview = text.as_str();
                    Frame::new()
                        .fill(p.editor_bg)
                        .stroke(Stroke::new(1.0_f32, p.control_border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ScrollArea::both()
                                .id_salt("json_output_scroll")
                                .max_height((editor_height - 26.0).max(100.0))
                                .show(ui, |ui| {
                                    let edit = TextEdit::multiline(&mut preview)
                                        .font(FontId::monospace(13.5))
                                        .frame(false)
                                        .interactive(true)
                                        .desired_width(f32::INFINITY);
                                    ui.add_sized(
                                        Vec2::new(
                                            ui.available_width(),
                                            (editor_height - 28.0).max(100.0),
                                        ),
                                        edit,
                                    );
                                });
                        });
                }
                JsonResult::Error(err) => {
                    Frame::new()
                        .fill(p.error_soft)
                        .stroke(Stroke::new(1.0_f32, p.error))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(
                                (available_width - 28.0).max(80.0),
                                (editor_height - 30.0).max(100.0),
                            ));
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    draw_semantic_status_icon(ui, true, false, p);
                                    ui.label(
                                        RichText::new(format!(
                                            "Invalid JSON (Line {}, Column {})",
                                            err.line, err.column
                                        ))
                                        .size(14.0)
                                        .strong()
                                        .color(p.error),
                                    );
                                });
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(&err.message)
                                        .size(13.0)
                                        .color(p.text_primary),
                                );
                                if !err.snippet.is_empty() {
                                    ui.add_space(10.0);
                                    Frame::new()
                                        .fill(p.editor_bg)
                                        .stroke(Stroke::new(1.0_f32, p.control_border))
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::same(10))
                                        .show(ui, |ui| {
                                            ScrollArea::horizontal()
                                                .id_salt("json_error_snippet_scroll")
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(&err.snippet)
                                                            .font(FontId::monospace(12.5))
                                                            .color(p.text_primary),
                                                    );
                                                });
                                        });
                                }
                            });
                        });
                }
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                stat_tag(ui, &counter, p);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let tag_color = match self.json.result {
                        JsonResult::Formatted { .. } => p.success,
                        JsonResult::Error(_) => p.error,
                        JsonResult::Empty => p.text_muted,
                    };
                    ui.label(RichText::new(mode_tag).size(11.5).color(tag_color));
                });
            });
        });

        if copy_clicked {
            if let JsonResult::Formatted { text, .. } = &self.json.result {
                let text = text.clone();
                self.copy_to_clipboard(ctx, text);
                self.json.copied_until = Some(Instant::now() + Duration::from_secs(2));
                self.json.status_message = "Copied JSON to clipboard".to_string();
            }
        }
        if empty_load_sample {
            self.json.load_sample();
        }
        if empty_paste {
            self.paste_into_json();
        }
    }
}

impl eframe::App for DevtoolsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = apply_theme(ctx, self.theme_mode);
        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);

        self.render_sidebar(ctx, &p);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.canvas_bg).inner_margin(Margin::symmetric(24, 18)))
            .show(ctx, |ui| match self.active_tool {
                ActiveTool::Base64 => self.render_base64_tool(ui, ctx, &p),
                ActiveTool::JsonFormatter => self.render_json_tool(ui, ctx, &p),
            });

        #[cfg(feature = "screenshot-cli")]
        self.screenshot.step(ctx);
    }
}

fn draw_hairline(ui: &mut egui::Ui, p: &Palette) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, p.hairline),
    );
}

fn render_footer_strip(
    ui: &mut egui::Ui,
    status_message: &str,
    is_error: bool,
    is_valid: bool,
    p: &Palette,
) {
    draw_hairline(ui, p);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        draw_semantic_status_icon(ui, is_error, is_valid, p);
        let status_color = if is_error {
            p.error
        } else if is_valid {
            p.text_primary
        } else {
            p.text_muted
        };
        ui.label(RichText::new(status_message).size(12.0).color(status_color));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new("Ctrl+1/2 switch tool · Ctrl+Shift+T theme · Ctrl+B sidebar")
                    .size(11.5)
                    .color(p.text_muted),
            );
        });
    });
}

fn parse_cli_args() -> (ActiveTool, Option<ThemeMode>, bool) {
    let mut tool = ActiveTool::Base64;
    let mut theme = None;
    let mut sample = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--sample" {
            sample = true;
            continue;
        }
        let tool_val = if arg == "--tool" {
            args.next()
        } else {
            arg.strip_prefix("--tool=").map(ToString::to_string)
        };
        if let Some(v) = tool_val {
            if v.eq_ignore_ascii_case("json") || v.eq_ignore_ascii_case("json-formatter") {
                tool = ActiveTool::JsonFormatter;
            } else if v.eq_ignore_ascii_case("base64") {
                tool = ActiveTool::Base64;
            }
            continue;
        }
        let theme_val = if arg == "--theme" {
            args.next()
        } else {
            arg.strip_prefix("--theme=").map(ToString::to_string)
        };
        if let Some(v) = theme_val {
            theme = ThemeMode::from_str(&v);
        }
    }
    (tool, theme, sample)
}

fn main() -> eframe::Result {
    #[cfg(feature = "screenshot-cli")]
    let screenshot = ScreenshotController::from_args();
    let (initial_tool, cli_theme, preload_sample) = parse_cli_args();
    let initial_theme = cli_theme.unwrap_or_else(load_saved_theme);

    #[cfg(feature = "screenshot-cli")]
    let is_screenshot = screenshot.is_active();
    #[cfg(not(feature = "screenshot-cli"))]
    let is_screenshot = false;

    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("devtools")
        .with_title("Devtools")
        .with_icon(std::sync::Arc::new(icon::build_app_icon()))
        .with_inner_size([1120.0, 680.0])
        .with_min_inner_size([780.0, 480.0]);

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[cfg(all(target_os = "macos", feature = "screenshot-cli"))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = if is_screenshot {
        Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }))
    } else {
        None
    };

    #[cfg(not(all(target_os = "macos", feature = "screenshot-cli")))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let native_options = eframe::NativeOptions {
        viewport,
        event_loop_builder,
        ..Default::default()
    };

    eframe::run_native(
        "Devtools",
        native_options,
        Box::new(move |_cc| {
            Ok(Box::new(DevtoolsApp::new(
                initial_tool,
                initial_theme,
                preload_sample,
                #[cfg(feature = "screenshot-cli")]
                screenshot,
            )))
        }),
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

    #[test]
    fn sample_json_formats_successfully() {
        let res = process_json(SAMPLE_JSON_TEXT, JsonMode::Format, JsonOptions::default());
        assert!(matches!(res, JsonResult::Formatted { .. }));
    }

    #[test]
    fn theme_mode_roundtrips_and_toggles() {
        assert_eq!(ThemeMode::from_str("light"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::from_str("DARK"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);
    }
}
