//! The content of the focus pill (`InfoFocus` in `IslandWindow.xaml`), in design units: at rest the small face, the
//! ring and the minutes; under the mouse the ring, the task and the buttons.

use ti_ui::controls::draw_ring;
use ti_ui::graphics::{Canvas, Rect};
use ti_ui::text::{TextAlign, TextStyle, measure_text};
use ti_ui::theme::{Theme, argb, mascot};

use super::alert::{self, Button, Pointer};

/// The face at 0.3 of its frame, and the room after it.
const FACE: f32 = 72.0;
const FACE_GAP: f32 = 10.0;
const RING: f32 = 20.0;
const TEXT_GAP: f32 = 8.0;
const BUTTONS_LEFT: f32 = 10.0;
const BUTTON: f32 = 30.0;
const BUTTON_GAP: f32 = 6.0;

/// Where everything is on a design of `size`.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// The island's size in design units.
    pub island: (f32, f32),
    pub size: (f32, f32),
    /// The top left corner of the face, when it shows.
    pub face: Option<(f32, f32)>,
    pub ring: (f32, f32),
    pub text: Rect,
    pub buttons: Vec<Rect>,
}

fn text_style() -> TextStyle {
    TextStyle::body(13.0, mascot::ISLAND_TEXT)
        .with_semi_bold(true)
        .with_ellipsis(true)
        .with_vertical_center(true)
}

/// `ApplyFocusLayout`. `buttons` are empty at rest; the face shows only there.
pub fn layout(words: &str, buttons: &[Button], mascot_on: bool) -> Layout {
    let hover = !buttons.is_empty();
    let most = if hover { 150.0 } else { 170.0 };
    let measured = measure_text(words, 10_000.0, 40.0, &text_style())
        .width
        .ceil()
        + 1.0;
    let text_width = measured.min(most);
    let face_width = if mascot_on && !hover {
        FACE + FACE_GAP
    } else {
        0.0
    };
    let widths = alert::button_widths(buttons);
    let row: f32 = widths.iter().map(|w| w + BUTTON_GAP).sum();
    let extra = if hover { BUTTONS_LEFT + row } else { 0.0 };
    let content = face_width + RING + TEXT_GAP + text_width + extra;
    let (island, design, height) = if hover {
        let w = (content.ceil() + 44.0).clamp(300.0, 520.0);
        ((w, 56.0), w.max(420.0), 56.0)
    } else {
        let w = if mascot_on { 220.0 } else { 160.0 };
        ((w, 36.0), 420.0, 36.0)
    };
    let x = ((design - content) / 2.0).round();
    let after_face = x + face_width;
    let text = Rect::from_xywh(after_face + RING + TEXT_GAP, 0.0, text_width, height);
    let mut left = text.right + BUTTONS_LEFT;
    let places = widths
        .iter()
        .map(|w| {
            let r = Rect::from_xywh(left, (height - BUTTON) / 2.0, *w, BUTTON);
            left += w + BUTTON_GAP;
            r
        })
        .collect();
    Layout {
        island,
        size: (design, height),
        face: (face_width > 0.0).then_some((x, (height - 19.0) / 2.0)),
        ring: (after_face + RING / 2.0, height / 2.0),
        text,
        buttons: places,
    }
}

pub struct Content<'a> {
    pub words: &'a str,
    pub fraction: f64,
    pub buttons: &'a [Button],
}

/// Everything but the face.
pub fn draw(
    canvas: &mut Canvas<'_>,
    theme: &Theme,
    content: &Content<'_>,
    at: &Layout,
    icons: &'static str,
    pointer: Pointer,
    opacity: f32,
) {
    if opacity <= 0.0 {
        return;
    }
    let everywhere = Rect::new(-8.0, -8.0, at.size.0 + 8.0, at.size.1 + 8.0);
    let glyph = TextStyle::body(9.0, mascot::ISLAND_TEXT)
        .with_family(icons)
        .with_align(TextAlign::Center)
        .with_vertical_center(true);
    canvas.with_opacity_layer(opacity, everywhere, |c| {
        let track = argb(0x33, 0xFF, 0xFF, 0xFF);
        draw_ring(c, at.ring, RING, 2.0, content.fraction, track, theme.accent);
        let face = Rect::from_xywh(at.ring.0 - 10.0, at.ring.1 - 10.0, RING, RING);
        c.draw_text("\u{E916}", face, &glyph);
        c.draw_text(content.words, at.text, &text_style());
        alert::draw_buttons(c, theme, content.buttons, &at.buttons, pointer);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(text: &str) -> Button {
        Button {
            text: text.into(),
            name: text.into(),
            primary: false,
        }
    }

    #[test]
    fn at_rest_the_island_is_narrower_without_the_face() {
        let with = layout("25 min", &[], true);
        assert_eq!(with.island, (220.0, 36.0));
        assert!(with.face.is_some());
        let without = layout("25 min", &[], false);
        assert_eq!(without.island, (160.0, 36.0));
        assert!(without.face.is_none());
        assert!(without.ring.0 > with.ring.0 - 82.0);
    }

    #[test]
    fn under_the_mouse_it_grows_to_fit_between_300_and_520() {
        let buttons = [button("Pause"), button("+5 min"), button("Stop")];
        let short = layout("1 min \u{b7} a", &buttons, true);
        assert!(short.island.0 >= 300.0 && short.island.1 == 56.0);
        assert!(short.face.is_none());
        let long = layout(&"A long task name ".repeat(9), &buttons, true);
        assert!(long.island.0 <= 520.0);
        assert!(long.text.right <= long.buttons[0].left);
        assert_eq!(long.buttons.len(), 3);
    }
}
