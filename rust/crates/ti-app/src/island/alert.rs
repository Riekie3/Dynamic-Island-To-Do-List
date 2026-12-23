//! The content of the reminder pill (`InfoAlert` in `IslandWindow.xaml`): a dot, the words and up to a few buttons, in
//! one row or two, in design units.

use ti_ui::graphics::{Canvas, Color, Rect};
use ti_ui::text::{TextStyle, measure_text};
use ti_ui::theme::{Theme, argb, mascot};

const DOT: f32 = 7.0;
const DOT_GAP: f32 = 8.0;
const BUTTON: f32 = 30.0;
const BUTTON_GAP: f32 = 6.0;
const BUTTONS_LEFT: f32 = 10.0;
/// Less room than this for the words next to the buttons: the buttons go below.
const LEAST_TEXT: f32 = 120.0;

#[derive(Clone, Debug)]
pub struct Button {
    pub text: String,
    /// Its name for screen readers.
    pub name: String,
    pub primary: bool,
}

/// Where everything is on a design of `size`.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub size: (f32, f32),
    pub dot: (f32, f32),
    pub text: Rect,
    pub buttons: Vec<Rect>,
}

/// The design is this wide for a pill of `width` (the pill clips the rest).
pub fn design_width(width: f32) -> f32 {
    width.max(420.0)
}

fn text_style(width: f32, color: Color) -> TextStyle {
    let size = if width >= 600.0 { 15.0 } else { 13.0 };
    TextStyle::body(size, color)
        .with_semi_bold(true)
        .with_ellipsis(true)
        .with_vertical_center(true)
}

fn button_style(color: Color) -> TextStyle {
    TextStyle::body(12.0, color)
        .with_semi_bold(true)
        .with_ellipsis(false)
        .with_vertical_center(true)
}

/// `BuildAlertButtons` and `ArrangeAlert`: a pill `width` wide with this text and these buttons.
pub fn layout(width: f32, text: &str, buttons: &[Button]) -> Layout {
    let design = design_width(width);
    let measured = measure_text(
        text,
        10_000.0,
        40.0,
        &text_style(width, mascot::ISLAND_TEXT),
    )
    .width
    .ceil()
        + 1.0;
    if buttons.is_empty() {
        let text_width = measured.min(width - 40.0);
        let x = (design - (DOT + DOT_GAP + text_width)) / 2.0;
        return Layout {
            size: (design, 36.0),
            dot: (x + DOT / 2.0, 18.0),
            text: Rect::from_xywh(x + DOT + DOT_GAP, 0.0, text_width, 36.0),
            buttons: Vec::new(),
        };
    }
    let widths = button_widths(buttons);
    let row: f32 = widths.iter().map(|w| w + BUTTON_GAP).sum();
    let inner = (width - 28.0).max(300.0);
    let left = (design - inner) / 2.0;
    let room = inner - DOT - DOT_GAP - row - BUTTONS_LEFT;
    let two_rows = room < LEAST_TEXT;
    let (height, dot, text, mut x, y) = if two_rows {
        let line = 18.0;
        let top = (72.0 - (line + 8.0 + BUTTON)) / 2.0;
        let text_width = measured.min(inner - DOT - DOT_GAP);
        (
            72.0,
            (left + DOT / 2.0, top + line / 2.0),
            Rect::from_xywh(left + DOT + DOT_GAP, top, text_width, line),
            left + (inner - row) / 2.0,
            top + line + 8.0,
        )
    } else {
        (
            56.0,
            (left + DOT / 2.0, 28.0),
            Rect::from_xywh(left + DOT + DOT_GAP, 0.0, measured.min(room), 56.0),
            left + inner - row,
            (56.0 - BUTTON) / 2.0,
        )
    };
    let places = widths
        .iter()
        .map(|w| {
            let r = Rect::from_xywh(x, y, *w, BUTTON);
            x += w + BUTTON_GAP;
            r
        })
        .collect();
    Layout {
        size: (design, height),
        dot,
        text,
        buttons: places,
    }
}

/// What the mouse does to the buttons.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub over: Option<usize>,
    pub pressed: bool,
}

pub struct Content<'a> {
    pub text: &'a str,
    /// The colour of the list of the task.
    pub dot: Color,
    pub width: f32,
    pub buttons: &'a [Button],
}

pub fn draw(
    canvas: &mut Canvas<'_>,
    theme: &Theme,
    content: &Content<'_>,
    at: &Layout,
    pointer: Pointer,
    opacity: f32,
) {
    if opacity <= 0.0 {
        return;
    }
    let everywhere = Rect::new(-8.0, -8.0, at.size.0 + 8.0, at.size.1 + 8.0);
    canvas.with_opacity_layer(opacity, everywhere, |c| {
        c.fill_ellipse(at.dot.0, at.dot.1, DOT / 2.0, DOT / 2.0, content.dot);
        c.draw_text(
            content.text,
            at.text,
            &text_style(content.width, mascot::ISLAND_TEXT),
        );
        draw_buttons(c, theme, content.buttons, &at.buttons, pointer);
    });
}

/// The small rounded buttons of the pill (`PillButton`, `PillButtonPrimary`).
pub fn draw_buttons(
    c: &mut Canvas<'_>,
    theme: &Theme,
    buttons: &[Button],
    places: &[Rect],
    pointer: Pointer,
) {
    {
        for (i, (button, place)) in buttons.iter().zip(places).enumerate() {
            let over = pointer.over == Some(i);
            let (back, text, fade) = if button.primary {
                let fade = match (over, pointer.pressed) {
                    (true, true) => 0.7,
                    (true, false) => 0.88,
                    _ => 1.0,
                };
                (theme.accent, theme.on_accent, fade)
            } else {
                let back = argb(if over { 0x40 } else { 0x26 }, 0xFF, 0xFF, 0xFF);
                let fade = if over && pointer.pressed { 0.8 } else { 1.0 };
                (back, mascot::ISLAND_TEXT, fade)
            };
            c.with_opacity_layer(fade, *place, |c| {
                c.fill_rounded_rect(*place, BUTTON / 2.0, back);
                let width = measure_text(&button.text, 1000.0, BUTTON, &button_style(text)).width;
                let inside = Rect::from_xywh(
                    place.left + (place.right - place.left - width) / 2.0,
                    place.top,
                    width + 1.0,
                    BUTTON,
                );
                c.draw_text(&button.text, inside, &button_style(text));
            });
        }
    }
}

/// How wide each button is.
pub fn button_widths(buttons: &[Button]) -> Vec<f32> {
    buttons
        .iter()
        .map(|b| {
            let t = measure_text(&b.text, 1000.0, BUTTON, &button_style(mascot::ISLAND_TEXT));
            t.width.ceil() + 24.0
        })
        .collect()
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
    fn without_buttons_the_pill_keeps_its_height() {
        let at = layout(420.0, "Ring the bank", &[]);
        assert_eq!(at.size, (420.0, 36.0));
        assert!(at.buttons.is_empty());
    }

    #[test]
    fn buttons_go_beside_the_words_and_below_them_when_there_is_no_room() {
        let few = [button("Done"), button("10 min")];
        assert_eq!(layout(420.0, "Ring the bank", &few).size.1, 56.0);
        let many = [
            button("Done"),
            button("10 minutes"),
            button("1 hour"),
            button("Tomorrow"),
        ];
        let at = layout(420.0, "Ring the bank", &many);
        assert_eq!(at.size.1, 72.0);
        assert!(at.buttons[0].top > at.text.bottom);
        // A wide pill has room for all of them beside the words.
        assert_eq!(layout(900.0, "Ring the bank", &many).size, (900.0, 56.0));
    }

    #[test]
    fn long_words_are_cut_to_the_room_there_is() {
        let long = "A very long task name ".repeat(10);
        let at = layout(420.0, &long, &[button("Done")]);
        assert!(at.text.right <= at.buttons[0].left);
    }
}
