//! The panel's drop shadow (`DropShadowEffect`: blur 28, 8 downwards, black), made once per shape and scale. It is cut
//! out under the panel; otherwise it would darken what the panel's own opacity lets through.

use ti_ui::graphics::{Canvas, Rect};

const BLUR: f32 = 28.0;
const DEPTH: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowShape {
    pub window: (f32, f32),
    pub body: Rect,
    /// Top left, top right, bottom right, bottom left.
    pub corners: [f32; 4],
    pub cut: Rect,
    pub cut_radius: f32,
}

#[derive(Default)]
pub struct Shadow {
    made: Option<(ShadowShape, f32, u32)>,
    pixels: Vec<u8>,
}

impl Shadow {
    pub fn release(&mut self) {
        self.made = None;
        self.pixels = Vec::new();
    }

    pub fn draw(&mut self, canvas: &mut Canvas<'_>, shape: &ShadowShape, strength: f32, fade: f32) {
        let dpi = canvas.dpi();
        let scale = dpi as f32 / 96.0;
        let width = (shape.window.0 * scale).round() as u32;
        let height = (shape.window.1 * scale).round() as u32;
        if self.made != Some((*shape, strength, dpi)) {
            self.pixels = render(shape, strength, scale, width as usize, height as usize);
            self.made = Some((*shape, strength, dpi));
        }
        let whole = Rect::new(0.0, 0.0, shape.window.0, shape.window.1);
        canvas.draw_bgra_bitmap(&self.pixels, width, height, width * 4, whole, None, fade);
    }
}

/// How much of the pixel at `(x, y)` lies inside the rounded rectangle (0 to 1).
fn cover(x: f32, y: f32, r: Rect, corners: [f32; 4]) -> f32 {
    let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
    let corner = match (x < cx, y < cy) {
        (true, true) => corners[0],
        (false, true) => corners[1],
        (false, false) => corners[2],
        (true, false) => corners[3],
    };
    let qx = (x - cx).abs() - (r.width() / 2.0 - corner);
    let qy = (y - cy).abs() - (r.height() / 2.0 - corner);
    let distance = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
    (0.5 - distance).clamp(0.0, 1.0)
}

fn render(shape: &ShadowShape, strength: f32, scale: f32, width: usize, height: usize) -> Vec<u8> {
    let scaled = |r: Rect, down: f32| {
        Rect::new(
            r.left * scale,
            (r.top + down) * scale,
            r.right * scale,
            (r.bottom + down) * scale,
        )
    };
    let body = scaled(shape.body, DEPTH);
    let corners = shape.corners.map(|c| c * scale);
    let mut alpha = vec![0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            alpha[y * width + x] = cover(x as f32 + 0.5, y as f32 + 0.5, body, corners);
        }
    }
    // Three box blurs come close to the soft edge of a Gaussian with a third of the blur radius.
    let sigma = BLUR * scale / 3.0;
    let half = ((((12.0 * sigma * sigma / 3.0) + 1.0).sqrt() - 1.0) / 2.0).round() as usize;
    let mut other = vec![0f32; alpha.len()];
    for _ in 0..3 {
        blur(&alpha, &mut other, height, width, width, 1, half);
        blur(&other, &mut alpha, width, height, 1, width, half);
    }
    let cut = scaled(shape.cut, 0.0);
    let cut_corners = [shape.cut_radius * scale; 4];
    let mut pixels = vec![0u8; alpha.len() * 4];
    for y in 0..height {
        for x in 0..width {
            let outside = 1.0 - cover(x as f32 + 0.5, y as f32 + 0.5, cut, cut_corners);
            let a = alpha[y * width + x] * outside * strength;
            pixels[(y * width + x) * 4 + 3] = (a * 255.0).round() as u8;
        }
    }
    pixels
}

/// A box blur along lines of `length` values `step` apart; line `i` starts at `i * line_step`.
fn blur(
    from: &[f32],
    to: &mut [f32],
    lines: usize,
    length: usize,
    line_step: usize,
    step: usize,
    half: usize,
) {
    let size = (2 * half + 1) as f32;
    for line in 0..lines {
        let at = |i: usize| from[line * line_step + i * step];
        let mut sum: f32 = (0..half.min(length)).map(at).sum();
        for i in 0..length {
            if i + half < length {
                sum += at(i + half);
            }
            if i > half {
                sum -= at(i - half - 1);
            }
            to[line * line_step + i * step] = sum / size;
        }
    }
}
