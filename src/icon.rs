use eframe::egui;

pub const ICON_SIZE: u32 = 128;

pub fn build_app_icon() -> egui::IconData {
    let size = ICON_SIZE as usize;
    let mut rgba = vec![0u8; size * size * 4];

    for py in 0..size {
        for px in 0..size {
            let mut bg_cov = 0.0_f32;
            let mut fg_cov = 0.0_f32;

            for sy in 0..4 {
                for sx in 0..4 {
                    let x = px as f32 + (sx as f32 + 0.5) * 0.25;
                    let y = py as f32 + (sy as f32 + 0.5) * 0.25;

                    if inside_rounded_rect(x, y, 8.0, 8.0, 120.0, 120.0, 24.0) {
                        bg_cov += 1.0;
                    }
                    if inside_letter_d(x, y) || inside_letter_t(x, y) {
                        fg_cov += 1.0;
                    }
                }
            }

            bg_cov /= 16.0;
            fg_cov /= 16.0;

            if bg_cov <= 0.0 {
                continue;
            }

            let t = ((px as f32 + py as f32) / (2.0 * size as f32)).clamp(0.0, 1.0);
            let br = 59.0 + (29.0 - 59.0) * t;
            let bg = 130.0 + (78.0 - 130.0) * t;
            let bb = 246.0 + (216.0 - 246.0) * t;

            let r = br + (255.0 - br) * fg_cov;
            let g = bg + (255.0 - bg) * fg_cov;
            let b = bb + (255.0 - bb) * fg_cov;

            let idx = (py * size + px) * 4;
            rgba[idx] = r.round() as u8;
            rgba[idx + 1] = g.round() as u8;
            rgba[idx + 2] = b.round() as u8;
            rgba[idx + 3] = (bg_cov * 255.0).round() as u8;
        }
    }

    egui::IconData {
        rgba,
        width: ICON_SIZE,
        height: ICON_SIZE,
    }
}

fn inside_rounded_rect(x: f32, y: f32, left: f32, top: f32, right: f32, bottom: f32, r: f32) -> bool {
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    let cx = x.clamp(left + r, right - r);
    let cy = y.clamp(top + r, bottom - r);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

fn inside_letter_d(x: f32, y: f32) -> bool {
    let top = 36.0;
    let bottom = 92.0;
    let left = 25.0;
    let stroke = 9.5;
    let arc_cx = 40.0;
    let arc_cy = 64.0;
    let outer_r = 28.0;
    let inner_r = outer_r - stroke;

    if y < top || y > bottom || x < left {
        return false;
    }
    if x <= left + stroke {
        return true;
    }
    if x <= arc_cx && (y <= top + stroke || y >= bottom - stroke) {
        return true;
    }
    if x >= arc_cx {
        let dx = x - arc_cx;
        let dy = y - arc_cy;
        let d2 = dx * dx + dy * dy;
        return d2 <= outer_r * outer_r && d2 >= inner_r * inner_r;
    }
    false
}

fn inside_letter_t(x: f32, y: f32) -> bool {
    let top = 36.0;
    let bottom = 92.0;
    let left = 70.0;
    let right = 104.0;
    let stroke = 9.5;
    let stem_left = 82.25;
    let stem_right = stem_left + stroke;

    if y >= top && y <= top + stroke && x >= left && x <= right {
        return true;
    }
    if y >= top && y <= bottom && x >= stem_left && x <= stem_right {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_dimensions_and_pixels_are_valid() {
        let icon = build_app_icon();
        assert_eq!(icon.width, ICON_SIZE);
        assert_eq!(icon.height, ICON_SIZE);
        assert_eq!(icon.rgba.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        let center = ((ICON_SIZE / 2) * ICON_SIZE + (ICON_SIZE / 2)) as usize * 4;
        assert_eq!(icon.rgba[center + 3], 255);
    }
}
