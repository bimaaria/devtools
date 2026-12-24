use eframe::egui;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

pub struct ScreenshotController {
    output_path: Option<PathBuf>,
    frame_count: u32,
    requested: bool,
    saved: bool,
}

impl ScreenshotController {
    pub fn from_args() -> Self {
        Self {
            output_path: parse_screenshot_arg(),
            frame_count: 0,
            requested: false,
            saved: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.output_path.is_some()
    }

    pub fn step(&mut self, ctx: &egui::Context) {
        let Some(path) = self.output_path.clone() else {
            return;
        };

        ctx.request_repaint();
        self.frame_count = self.frame_count.saturating_add(1);

        let captured = ctx.input(|input| {
            input.raw.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });

        if let Some(image) = captured {
            if !self.saved {
                if let Err(err) = save_color_image_png(&path, &image) {
                    eprintln!("Failed to save screenshot to {}: {}", path.display(), err);
                }
                self.saved = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }

        if !self.requested && self.frame_count >= 120 {
            self.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::UserData::default(),
            ));
        }

        if self.frame_count >= 360 {
            eprintln!("Timed out waiting for screenshot capture.");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

pub fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            return args.next().map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--screenshot=") {
            if !value.is_empty() {
                return Some(PathBuf::from(value));
            }
        }
    }
    None
}

fn save_color_image_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    let width = image.size[0] as u32;
    let height = image.size[1] as u32;
    if width == 0 || height == 0 {
        return Err("Screenshot image has zero dimensions".to_string());
    }

    let file = File::create(path).map_err(|e| e.to_string())?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut png_writer = encoder.write_header().map_err(|e| e.to_string())?;
    let mut rgba = Vec::with_capacity(image.pixels.len() * 4);
    for pixel in &image.pixels {
        rgba.extend_from_slice(&pixel.to_srgba_unmultiplied());
    }
    png_writer
        .write_image_data(&rgba)
        .map_err(|e| e.to_string())?;

    Ok(())
}
