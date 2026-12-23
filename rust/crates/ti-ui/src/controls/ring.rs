//! `Controls/ProgressRing.cs`: a track, and the share done as an arc clockwise from the top. Nothing animates.

use crate::geometry::PathData;
use crate::graphics::{Brush, Canvas, Color};

/// `size` is the outer width and height; the stroke is inside it.
pub fn draw_ring(
    canvas: &mut Canvas<'_>,
    centre: (f32, f32),
    size: f32,
    thickness: f32,
    fraction: f64,
    track: Color,
    arc: Color,
) {
    let (cx, cy) = centre;
    let r = (size - thickness) / 2.0;
    if r <= 0.0 {
        return;
    }
    canvas.draw_ellipse(cx, cy, r, r, thickness, track);
    let f = fraction.clamp(0.0, 1.0) as f32;
    if f <= 0.0 {
        return;
    }
    if f >= 0.999 {
        canvas.draw_ellipse(cx, cy, r, r, thickness, arc);
        return;
    }
    if let Ok(path) = PathData::parse(&arc_path(centre, r, f)) {
        canvas.stroke_path(&path, &Brush::Solid(arc), thickness, true);
    }
}

/// From the top, clockwise; the large arc past one half.
fn arc_path((cx, cy): (f32, f32), r: f32, fraction: f32) -> String {
    let a = fraction * std::f32::consts::TAU;
    let large = u8::from(fraction > 0.5);
    format!(
        "M{cx},{} A{r},{r} 0 {large} 1 {},{}",
        cy - r,
        cx + r * a.sin(),
        cy - r * a.cos(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::OffscreenSurface;

    fn alpha_at(fraction: f64, x: u32, y: u32) -> u8 {
        let mut surface = OffscreenSurface::new(20, 20).expect("a surface");
        let track = Color::new(1.0, 1.0, 1.0, 0.2);
        surface
            .paint(96, |c| {
                draw_ring(c, (10.0, 10.0), 20.0, 2.0, fraction, track, Color::WHITE);
            })
            .expect("drawn");
        surface.pixels()[((y * 20 + x) * 4 + 3) as usize]
    }

    #[test]
    fn the_arc_covers_its_share_clockwise_from_the_top() {
        // Right side (3 o'clock), bottom and left, of a ring of radius 9.
        let (right, bottom, left) = ((18, 9), (9, 18), (1, 9));
        for (fraction, full) in [(0.0, [false; 3]), (0.35, [true, false, false])] {
            for (i, (x, y)) in [right, bottom, left].into_iter().enumerate() {
                assert_eq!(alpha_at(fraction, x, y) > 200, full[i], "{fraction} {i}");
            }
        }
        assert!(alpha_at(0.6, bottom.0, bottom.1) > 200);
        assert!(alpha_at(1.0, left.0, left.1) > 200);
        assert!(alpha_at(0.0, left.0, left.1) > 0, "the track shows");
    }
}
