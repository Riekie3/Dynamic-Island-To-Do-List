//! The content of the Info pill (`InfoCount` in `IslandWindow.xaml`): ring, count and chevron, on a 420 x 36 design.

use ti_ui::geometry::PathData;
use ti_ui::graphics::{Brush, Canvas, Rect};
use ti_ui::text::{TextAlign, TextStyle, measure_text};
use ti_ui::theme::{Theme, argb, mascot};

pub const SIZE: (f32, f32) = (420.0, 36.0);

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub text: String,
    pub fraction: f64,
    pub has_overdue: bool,
}

/// The ring of `ProgressRing.cs`: a track, and an arc clockwise from the top.
fn ring(canvas: &mut Canvas<'_>, theme: &Theme, centre: (f32, f32), fraction: f64) {
    let (cx, cy) = centre;
    let r = (20.0 - 2.0) / 2.0;
    canvas.draw_ellipse(cx, cy, r, r, 2.0, argb(0x33, 0xFF, 0xFF, 0xFF));
    let f = fraction.clamp(0.0, 1.0) as f32;
    if f <= 0.0 {
        return;
    }
    if f >= 0.999 {
        canvas.draw_ellipse(cx, cy, r, r, 2.0, theme.accent);
        return;
    }
    let a = f * std::f32::consts::TAU;
    let large = u8::from(f > 0.5);
    let arc = format!(
        "M{cx},{} A{r},{r} 0 {large} 1 {},{}",
        cy - r,
        cx + r * a.sin(),
        cy - r * a.cos(),
    );
    if let Ok(path) = PathData::parse(&arc) {
        canvas.stroke_path(&path, &Brush::Solid(theme.accent), 2.0, true);
    }
}

/// Draws in design units; `icons` is the installed icon font.
pub fn draw(
    canvas: &mut Canvas<'_>,
    theme: &Theme,
    info: &Info,
    icons: &'static str,
    opacity: f32,
) {
    if opacity <= 0.0 {
        return;
    }
    let everywhere = Rect::new(-8.0, -8.0, SIZE.0 + 8.0, SIZE.1 + 8.0);
    let text = TextStyle::body(13.0, mascot::ISLAND_TEXT).with_semi_bold(true);
    let text = text.with_ellipsis(false).with_vertical_center(true);
    let chevron = TextStyle::body(10.0, mascot::ISLAND_TEXT_SECONDARY)
        .with_family(icons)
        .with_vertical_center(true);
    let check = TextStyle::body(9.0, mascot::ISLAND_TEXT)
        .with_family(icons)
        .with_align(TextAlign::Center)
        .with_vertical_center(true);
    let text_width = measure_text(&info.text, 1000.0, SIZE.1, &text).width.ceil();
    let chevron_width = 10.0;
    let width = 20.0 + 8.0 + text_width + 7.0 + chevron_width;
    let x = ((SIZE.0 - width) / 2.0).round();
    canvas.with_opacity_layer(opacity, everywhere, |c| {
        let top = (SIZE.1 - 20.0) / 2.0;
        ring(c, theme, (x + 10.0, top + 10.0), info.fraction);
        c.draw_text("\u{E73E}", Rect::from_xywh(x, top, 20.0, 20.0), &check);
        if info.has_overdue {
            c.fill_ellipse(x + 19.0, top + 2.0, 3.0, 3.0, theme.overdue);
        }
        let after = x + 28.0;
        c.draw_text(
            &info.text,
            Rect::from_xywh(after, 0.0, text_width + 2.0, SIZE.1),
            &text,
        );
        let end = after + text_width + 7.0;
        c.draw_text(
            "\u{E70D}",
            Rect::from_xywh(end, 0.0, chevron_width + 4.0, SIZE.1),
            &chevron,
        );
    });
}
