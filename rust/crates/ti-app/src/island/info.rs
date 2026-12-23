//! The content of the Info pill (`InfoCount` in `IslandWindow.xaml`): ring, count and chevron, on a 420 x 36 design.

use ti_ui::controls::draw_ring;
use ti_ui::graphics::{Canvas, Color, Rect};
use ti_ui::text::{TextAlign, TextStyle, measure_text};
use ti_ui::theme::{Theme, argb, mascot};

pub const SIZE: (f32, f32) = (420.0, 36.0);

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub text: String,
    pub fraction: f64,
    pub has_overdue: bool,
}

/// What moves on the pill.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// A new count comes up from below while it fades in.
    pub slide: f32,
    pub text_alpha: f32,
    /// The chevron of the classic pill moves down under the mouse.
    pub nudge: f32,
    /// The count fades out as the top task fades in.
    pub count: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            slide: 0.0,
            text_alpha: 1.0,
            nudge: 0.0,
            count: 1.0,
        }
    }
}

/// The top task, shown on a longer hover (`InfoPeek`).
pub fn draw_peek(canvas: &mut Canvas<'_>, title: &str, dot: Color, opacity: f32) {
    if opacity <= 0.0 {
        return;
    }
    let everywhere = Rect::new(-8.0, -8.0, SIZE.0 + 8.0, SIZE.1 + 8.0);
    let style = TextStyle::body(13.0, mascot::ISLAND_TEXT)
        .with_semi_bold(true)
        .with_ellipsis(true)
        .with_vertical_center(true);
    let width = (measure_text(title, 10_000.0, SIZE.1, &style).width.ceil() + 1.0).min(290.0);
    let x = ((SIZE.0 - (7.0 + 8.0 + width)) / 2.0).round();
    canvas.with_opacity_layer(opacity, everywhere, |c| {
        c.fill_ellipse(x + 3.5, SIZE.1 / 2.0, 3.5, 3.5, dot);
        c.draw_text(title, Rect::from_xywh(x + 15.0, 0.0, width, SIZE.1), &style);
    });
}

/// Draws in design units; `icons` is the installed icon font.
pub fn draw(
    canvas: &mut Canvas<'_>,
    theme: &Theme,
    info: &Info,
    icons: &'static str,
    motion: Motion,
    opacity: f32,
) {
    let opacity = opacity * motion.count;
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
        let track = argb(0x33, 0xFF, 0xFF, 0xFF);
        let centre = (x + 10.0, top + 10.0);
        draw_ring(c, centre, 20.0, 2.0, info.fraction, track, theme.accent);
        c.draw_text("\u{E73E}", Rect::from_xywh(x, top, 20.0, 20.0), &check);
        if info.has_overdue {
            c.fill_ellipse(x + 19.0, top + 2.0, 3.0, 3.0, theme.overdue);
        }
        let after = x + 28.0;
        let count = Rect::from_xywh(after, motion.slide, text_width + 2.0, SIZE.1);
        c.with_opacity_layer(motion.text_alpha, everywhere, |c| {
            c.draw_text(&info.text, count, &text);
        });
        let end = after + text_width + 7.0;
        c.draw_text(
            "\u{E70D}",
            Rect::from_xywh(end, motion.nudge, chevron_width + 4.0, SIZE.1),
            &chevron,
        );
    });
}
