//! `TrayIconArt.cs`: the tray icon, drawn in memory: the island's notch with two eyes, white on a dark taskbar and
//! near-black on a light one, dimmed while paused.

const DARK: [u8; 3] = [0x1C, 0x1C, 0x1E];
const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
/// Samples each way in a pixel, for smooth edges.
const SAMPLES: u32 = 8;

/// Straight BGRA, `size` x `size`.
pub fn render(size: u32, light_taskbar: bool, paused: bool) -> Vec<u8> {
    let s = f64::from(size);
    let (glyph, eye) = if light_taskbar {
        (DARK, WHITE)
    } else {
        (WHITE, DARK)
    };
    let (w, h) = (s * 0.94, s * 0.56);
    let (left, top) = ((s - w) / 2.0, (s - h) / 2.0);
    let radius = h * 0.42;
    let er = (s * 0.085).max(1.1);
    let eye_y = top + h * 0.5;
    let in_body = |x: f64, y: f64| {
        if x < left || x > left + w || y < top || y > top + h {
            return false;
        }
        let dx = (left + radius - x).max(x - (left + w - radius)).max(0.0);
        let dy = (top + radius - y).max(y - (top + h - radius)).max(0.0);
        dx * dx + dy * dy <= radius * radius
    };
    let in_eye = |x: f64, y: f64| {
        [-0.2, 0.2].iter().any(|side| {
            let dx = (x - (s / 2.0 + w * side)) / er;
            let dy = (y - eye_y) / (er * 1.25);
            dx * dx + dy * dy <= 1.0
        })
    };
    let fade = if paused { 0.45 } else { 1.0 };
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0u32; 3];
            let mut covered = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let at =
                        |p: u32, n: u32| f64::from(p) + (f64::from(n) + 0.5) / f64::from(SAMPLES);
                    let (x, y) = (at(px, sx), at(py, sy));
                    let colour = if in_eye(x, y) {
                        eye
                    } else if in_body(x, y) {
                        glyph
                    } else {
                        continue;
                    };
                    covered += 1;
                    for (total, part) in sum.iter_mut().zip(colour) {
                        *total += u32::from(part);
                    }
                }
            }
            let [r, g, b] = sum.map(|c| c.checked_div(covered).unwrap_or(0) as u8);
            let alpha = f64::from(covered) / f64::from(SAMPLES * SAMPLES) * fade;
            pixels.extend([b, g, r, (alpha * 255.0).round() as u8]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(p: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [p[i], p[i + 1], p[i + 2], p[i + 3]]
    }

    #[test]
    fn a_white_notch_with_dark_eyes_on_a_dark_taskbar() {
        let p = render(32, false, false);
        assert_eq!(pixel(&p, 32, 0, 0)[3], 0);
        assert_eq!(pixel(&p, 32, 16, 16), [0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(pixel(&p, 32, 10, 16), [0x1E, 0x1C, 0x1C, 0xFF]);
        assert_eq!(pixel(&render(32, true, false), 32, 16, 16)[0], 0x1E);
        assert_eq!(pixel(&render(32, false, true), 32, 16, 16)[3], 115);
    }
}

#[cfg(test)]
mod pictures {
    /// Writes the icons for the comparison with the app's own drawing: `TASKISLAND_ICONS=<folder>`.
    #[test]
    fn are_written_when_a_folder_is_named() {
        let Some(folder) = std::env::var_os("TASKISLAND_ICONS") else {
            return;
        };
        let folder = std::path::PathBuf::from(folder);
        for size in [16, 32] {
            for (name, light, paused) in [
                ("dark", false, false),
                ("light", true, false),
                ("paused", false, true),
            ] {
                let pixels = super::render(size, light, paused);
                std::fs::write(folder.join(format!("rs-{name}-{size}.raw")), pixels).unwrap();
            }
        }
    }
}
