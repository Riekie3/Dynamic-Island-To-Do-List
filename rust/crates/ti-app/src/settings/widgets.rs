//! The widgets of the Settings window: its controls, text, cards and rows. What they show is read from [`Shared`] when
//! they are built; what the user does goes into [`Shared::acts`].

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ti_ui::access::{AccessNode, Role};
use ti_ui::controls::{ButtonStyle, State, icon_font, look};
use ti_ui::graphics::{Color, Rect};
use ti_ui::text::{TextAlign, TextStyle, installed_font, measure_text};
use ti_ui::theme::DISPLAY_FONTS;
use ti_ui::widget::{
    Constraints, Event, EventCtx, EventResponse, FocusStop, PaintCtx, Size, Widget, WidgetId,
};
use ti_ui::window::{CursorKind, MouseButton};

/// What the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// A command for the brain.
    Send(String),
    /// One row of a page, by the name of the C# property.
    Set(&'static str, serde_json::Value),
    Nav(usize),
    /// Open the drop-down of this row, under this place (DIPs of the window).
    Combo(&'static str, Rect),
    /// The shortcut box got these keys.
    Rebind(String),
    /// The keyboard leaves the shortcut box.
    Unfocus,
    /// A button of a dialog, by its position.
    Press(usize),
    /// A colour of the list editor.
    Pick(String),
    /// "Move the tasks" (true) or "delete them" (false) in the delete-list dialog.
    Choose(bool),
}

/// What the widgets and the window share.
#[derive(Default)]
pub struct Shared {
    pub acts: Vec<Act>,
    /// Ids that stay with a control when the page is built again, so focus and drags survive it.
    pub(crate) ids: HashMap<String, WidgetId>,
    /// The control the left button went down on.
    pub pressed: Option<WidgetId>,
    pub dragging: Option<WidgetId>,
    /// Under the shortcut box: why the last shortcut was refused.
    pub hint: String,
    /// The colour chosen in the list editor.
    pub picked: String,
    /// The delete-list dialog moves the tasks (not: deletes them).
    pub move_tasks: bool,
}

pub type Data = Rc<RefCell<Shared>>;

pub fn id_of(data: &Data, key: &str) -> WidgetId {
    *data
        .borrow_mut()
        .ids
        .entry(key.to_owned())
        .or_insert_with(WidgetId::next)
}

/// The setting a slider with this id moves.
pub fn slider_key(data: &Data, id: WidgetId) -> Option<&'static str> {
    let data = data.borrow();
    [
        "NotchWidth",
        "HorizontalOffset",
        "TopMargin",
        "PanelOpacity",
    ]
    .into_iter()
    .find(|key| data.ids.get(*key) == Some(&id))
}

/// The kinds of text of `SettingsWindow.xaml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// 13 px, primary.
    Body,
    /// A `TextBlock` without a style: 12 px, primary.
    Plain,
    /// `MutedText`.
    Muted,
    /// `WarnText`.
    Warn,
    /// The title of a dialog.
    Title,
    /// The message under it.
    Message,
    /// `PageTitle`.
    PageTitle,
    /// `SectionLabel`.
    Section,
    /// The "Settings" heading of the navigation.
    Heading,
    /// The program's name on the About page.
    Name,
}

fn style_of(tone: Tone, theme: &ti_ui::theme::Theme) -> TextStyle {
    let display = |size: f32, color: Color| {
        TextStyle::display(size, color).with_family(installed_font(&DISPLAY_FONTS))
    };
    match tone {
        Tone::Body => TextStyle::body(13.0, theme.text_primary),
        Tone::Plain => TextStyle::body(12.0, theme.text_primary),
        Tone::Muted => TextStyle::body(12.0, theme.text_secondary),
        Tone::Warn => TextStyle::body(12.0, theme.overdue),
        Tone::Title => display(17.0, theme.text_primary).with_semi_bold(true),
        Tone::Message => TextStyle::body(13.0, theme.text_secondary),
        Tone::PageTitle => display(20.0, theme.text_primary).with_semi_bold(true),
        Tone::Section => TextStyle::body(12.0, theme.text_secondary).with_semi_bold(true),
        Tone::Heading => display(18.0, theme.text_primary).with_semi_bold(true),
        Tone::Name => display(22.0, theme.text_primary).with_semi_bold(true),
    }
    .with_wrap(true)
    .with_ellipsis(false)
}

/// Text that wraps, with the XAML margin around it. Empty text takes no room.
pub struct Label {
    id: WidgetId,
    text: String,
    tone: Tone,
    theme: ti_ui::theme::Theme,
    /// Left, top, right, bottom.
    margin: (f32, f32, f32, f32),
    fixed: Option<f32>,
    /// The text ends at the right edge (the value next to a slider).
    trailing: bool,
    bounds: Rect,
}

impl Label {
    pub fn new(text: impl Into<String>, tone: Tone, theme: &ti_ui::theme::Theme) -> Self {
        Self {
            id: WidgetId::next(),
            text: text.into(),
            tone,
            theme: *theme,
            margin: (0.0, 0.0, 0.0, 0.0),
            fixed: None,
            trailing: false,
            bounds: Rect::default(),
        }
    }

    pub fn margin(mut self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        self.margin = (left, top, right, bottom);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.fixed = Some(width);
        self
    }

    pub fn right(mut self) -> Self {
        self.trailing = true;
        self
    }

    fn height(&self, width: f32) -> f32 {
        let style = style_of(self.tone, &self.theme);
        measure_text(&self.text, width.max(1.0), 10_000.0, &style)
            .height
            .ceil()
    }
}

impl Widget for Label {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        if self.text.is_empty() {
            return constraints.constrain(Size::new(0.0, 0.0));
        }
        let (left, top, right, bottom) = self.margin;
        let room = if let Some(width) = self.fixed {
            width
        } else if constraints.max_width.is_finite() {
            (constraints.max_width - left - right).max(1.0)
        } else {
            4000.0
        };
        let width = self.fixed.unwrap_or_else(|| {
            let style = style_of(self.tone, &self.theme);
            measure_text(&self.text, room, 10_000.0, &style)
                .width
                .ceil()
        });
        constraints.constrain(Size::new(
            width + left + right,
            self.height(room) + top + bottom,
        ))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        if self.text.is_empty() {
            return;
        }
        let (left, top, right, bottom) = self.margin;
        let b = self.bounds;
        let inner = Rect::new(
            b.left + left,
            b.top + top,
            b.right - right,
            b.bottom - bottom,
        );
        let mut style = style_of(self.tone, ctx.theme);
        if self.trailing {
            style = style
                .with_align(TextAlign::Right)
                .with_vertical_center(true);
        }
        // A hair of room, so that rounding never wraps a line that fitted when measured.
        ctx.canvas.draw_text(
            &self.text,
            Rect::new(inner.left, inner.top, inner.right + 1.0, inner.bottom),
            &style,
        );
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        if !self.text.is_empty() {
            out.push(AccessNode::new(
                self.id,
                Role::Label,
                self.text.as_str(),
                self.bounds,
            ));
        }
    }

    fn hit_test(&self, _x: f32, _y: f32) -> Option<WidgetId> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A push button, toggle switch, segment, navigation entry, slider, drop-down or shortcut box.
#[derive(Clone, Debug)]
pub enum Kind {
    Push {
        label: String,
        style: ButtonStyle,
        act: Act,
    },
    /// The small icon buttons of the Lists page.
    Glyph {
        glyph: char,
        act: Act,
    },
    Toggle {
        key: &'static str,
        on: bool,
    },
    Segment {
        key: &'static str,
        index: usize,
        on: bool,
    },
    Nav {
        index: usize,
        on: bool,
    },
    Slider {
        key: &'static str,
        value: f64,
        min: f64,
        max: f64,
        small: f64,
        large: f64,
    },
    Combo {
        key: &'static str,
        text: String,
    },
    Hotkey {
        text: String,
    },
    /// One of the two choices of the delete-list dialog.
    Radio {
        moves: bool,
        danger: bool,
    },
    /// A colour of the list editor.
    Swatch {
        hex: String,
        color: Color,
    },
}

pub struct Control {
    id: WidgetId,
    kind: Kind,
    /// Spoken by screen readers, and how the UI tests find it.
    name: String,
    enabled: bool,
    data: Data,
    bounds: Rect,
    /// The text of a push button or segment, measured once.
    wide: f32,
}

const THUMB: f32 = 16.0;

impl Control {
    pub fn new(data: &Data, id: &str, kind: Kind, name: impl Into<String>) -> Self {
        let wide = match &kind {
            Kind::Push { label, .. } => width_of(label, 13.0, true) + 32.0,
            _ => 0.0,
        };
        Self {
            id: id_of(data, id),
            kind,
            name: name.into(),
            enabled: true,
            data: data.clone(),
            bounds: Rect::default(),
            wide,
        }
    }

    pub fn enabled_if(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    fn push(&self, act: Act) {
        self.data.borrow_mut().acts.push(act);
    }

    /// A click, Space or Enter.
    fn activate(&self) {
        match &self.kind {
            Kind::Push { act, .. } | Kind::Glyph { act, .. } => self.push(act.clone()),
            Kind::Toggle { key, on } => self.push(Act::Set(key, (!on).into())),
            Kind::Segment { key, index, on } => {
                if !on {
                    self.push(Act::Set(key, (*index).into()));
                }
            }
            Kind::Nav { index, .. } => self.push(Act::Nav(*index)),
            Kind::Radio { moves, .. } => self.push(Act::Choose(*moves)),
            Kind::Swatch { hex, .. } => self.push(Act::Pick(hex.clone())),
            Kind::Combo { key, .. } => self.push(Act::Combo(key, self.bounds)),
            Kind::Slider { .. } | Kind::Hotkey { .. } => {}
        }
    }

    fn set_value(&self, key: &'static str, value: f64, min: f64, max: f64, small: f64) {
        let stepped = ((value - min) / small).round() * small + min;
        // Whole numbers go as such; opacity keeps two places.
        let stepped = (stepped.clamp(min, max) * 100.0).round() / 100.0;
        self.push(Act::Set(key, stepped.into()));
    }

    fn slide_to(&self, x: f32) {
        let Kind::Slider {
            key,
            min,
            max,
            small,
            ..
        } = self.kind
        else {
            return;
        };
        let room = f64::from(self.bounds.width() - THUMB).max(1.0);
        let part = (f64::from(x - self.bounds.left - THUMB / 2.0) / room).clamp(0.0, 1.0);
        self.set_value(key, min + part * (max - min), min, max, small);
    }

    fn key(&mut self, vk: u32, event: &Event) -> EventResponse {
        let Event::KeyDown { modifiers, .. } = *event else {
            return EventResponse::IGNORED;
        };
        match self.kind {
            Kind::Hotkey { .. } => {
                self.capture(vk, modifiers.ctrl, modifiers.alt, modifiers.shift);
                EventResponse::REPAINT
            }
            Kind::Slider {
                key,
                value,
                min,
                max,
                small,
                large,
            } => {
                let to = match vk {
                    0x25 | 0x28 => value - small,
                    0x26 | 0x27 => value + small,
                    0x21 => value + large,
                    0x22 => value - large,
                    0x24 => min,
                    0x23 => max,
                    _ => return EventResponse::IGNORED,
                };
                self.set_value(key, to, min, max, small);
                EventResponse::REPAINT
            }
            _ if vk == 0x20 || vk == 0x0D => {
                self.activate();
                EventResponse::REPAINT
            }
            _ => EventResponse::IGNORED,
        }
    }

    /// `HotkeyBox.OnPreviewKeyDown`.
    fn capture(&mut self, vk: u32, ctrl: bool, alt: bool, shift: bool) {
        if vk == 0x1B {
            self.data.borrow_mut().hint.clear();
            self.push(Act::Unfocus);
            return;
        }
        // Modifiers on their own, and keys Windows is still putting together.
        if matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0 | 0xE5 | 0xE7) {
            return;
        }
        let win = ti_win::desktop::windows_key_down();
        let Some(name) = key_name(vk) else {
            self.data.borrow_mut().hint =
                "That key can't be used. Use a letter, a digit, F1\u{2013}F24 or Space.".into();
            return;
        };
        if [ctrl, alt, shift, win].iter().filter(|held| **held).count() < 2 {
            self.data.borrow_mut().hint =
                "Use at least two of Ctrl, Alt, Shift, Win with the key, so it doesn't clash \
                                           with other apps."
                    .into();
            return;
        }
        let mut text = String::new();
        for (held, part) in [
            (ctrl, "Ctrl+"),
            (alt, "Alt+"),
            (shift, "Shift+"),
            (win, "Win+"),
        ] {
            if held {
                text.push_str(part);
            }
        }
        text.push_str(&name);
        self.push(Act::Rebind(text));
    }

    fn paint_slider(&self, ctx: &mut PaintCtx<'_, '_>, value: f64, min: f64, max: f64) {
        let theme = ctx.theme;
        let b = self.bounds;
        let middle = (b.top + b.bottom) / 2.0;
        let line = |from: f32, to: f32| Rect::new(from, middle - 2.0, to, middle + 2.0);
        ctx.canvas
            .fill_rounded_rect(line(b.left, b.right), 2.0, theme.surface_pressed);
        let part = ((value - min) / (max - min)).clamp(0.0, 1.0) as f32;
        let center = b.left + THUMB / 2.0 + part * (b.width() - THUMB);
        ctx.canvas
            .fill_rounded_rect(line(b.left, center), 2.0, theme.accent);
        ctx.canvas
            .fill_ellipse(center, middle, THUMB / 2.0, THUMB / 2.0, theme.accent);
        ctx.canvas.fill_ellipse(
            center,
            middle,
            THUMB / 2.0 - 2.0,
            THUMB / 2.0 - 2.0,
            theme.on_accent,
        );
    }
}

/// `HotkeyGesture.KeyName` of the keys that may be used.
fn key_name(vk: u32) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from),
        0x20 => Some("Space".into()),
        0x70..=0x87 => Some(format!("F{}", vk - 0x70 + 1)),
        _ => None,
    }
}

fn width_of(text: &str, size: f32, bold: bool) -> f32 {
    let style = TextStyle::body(size, Color::WHITE)
        .with_semi_bold(bold)
        .with_ellipsis(false);
    measure_text(text, 4000.0, 40.0, &style).width.ceil()
}

fn centered(size: f32, color: Color, bold: bool) -> TextStyle {
    TextStyle::body(size, color)
        .with_semi_bold(bold)
        .with_align(TextAlign::Center)
        .with_vertical_center(true)
        .with_ellipsis(false)
}

impl Widget for Control {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn enabled(&self) -> bool {
        self.enabled
    }

    fn focusable(&self) -> bool {
        self.enabled
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let size = match &self.kind {
            Kind::Push { .. } => Size::new(self.wide, 32.0),
            Kind::Glyph { .. } => Size::new(32.0, 30.0),
            Kind::Toggle { .. } => Size::new(42.0, 24.0),
            // `Padding="12,0" Margin="0,0,4,0"`; the name is "Title: option".
            Kind::Segment { .. } => {
                let option = self
                    .name
                    .split_once(": ")
                    .map_or(self.name.as_str(), |p| p.1);
                Size::new(width_of(option, 12.0, false) + 30.0, 30.0)
            }
            Kind::Nav { .. } => Size::new(constraints.max_width.min(154.0), 38.0),
            Kind::Radio { .. } => Size::new(width_of(&self.name, 13.0, false) + 24.0, 20.0),
            Kind::Swatch { .. } => Size::new(28.0, 28.0),
            Kind::Slider { .. } => Size::new(190.0, 22.0),
            Kind::Combo { text, .. } => {
                Size::new((width_of(text, 13.0, false) + 44.0).max(200.0), 32.0)
            }
            Kind::Hotkey { text } => {
                let shown = width_of(text, 13.0, true).max(width_of("Press keys...", 13.0, true));
                Size::new((shown + 26.0).max(160.0), 32.0)
            }
        };
        constraints.constrain(size)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn cursor(&self, _x: f32, _y: f32) -> CursorKind {
        if self.enabled {
            CursorKind::Hand
        } else {
            CursorKind::Arrow
        }
    }

    fn tooltip(&self, _x: f32, _y: f32) -> Option<&str> {
        match &self.kind {
            Kind::Glyph { .. } => Some(self.name.as_str()),
            Kind::Swatch { hex, .. } => Some(hex.as_str()),
            _ => None,
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let hover = self.enabled && ctx.is_hovered(self.id);
        let pressed = hover && self.data.borrow().pressed == Some(self.id);
        let ring = ctx.focus_ring(self.id);
        let off = !self.enabled || ctx.disabled;
        let opacity = match &self.kind {
            Kind::Toggle { .. } | Kind::Combo { .. } if off => 0.4,
            Kind::Glyph { .. } if off => 0.3,
            Kind::Toggle { .. } | Kind::Combo { .. } | Kind::Hotkey { .. } if hover => 0.88,
            Kind::Segment { .. } if hover => 0.85,
            _ => 1.0,
        };
        let b = self.bounds;
        let outer = Rect::new(b.left - 2.0, b.top - 2.0, b.right + 2.0, b.bottom + 2.0);
        ctx.with_opacity(opacity, outer, |ctx| {
            let theme = ctx.theme;
            let mut radius = 8.0;
            let mut around = self.bounds;
            match &self.kind {
                Kind::Push { label, style, .. } => {
                    radius = 9.0;
                    let state = State {
                        hover,
                        pressed,
                        focused: ring,
                        disabled: off,
                        ..State::default()
                    };
                    let l = look(*style, state, theme, theme.accent_soft, theme.accent);
                    ctx.with_opacity(l.opacity, self.bounds, |ctx| {
                        ctx.canvas.fill_rounded_rect(self.bounds, radius, l.fill);
                        ctx.canvas
                            .draw_text(label, self.bounds, &centered(13.0, l.text, true));
                    });
                }
                Kind::Glyph { glyph, .. } => {
                    around = Rect::new(b.left + 2.0, b.top, b.right, b.bottom);
                    let mut color = theme.text_secondary;
                    if hover {
                        ctx.canvas
                            .fill_rounded_rect(around, 8.0, theme.surface_pressed);
                        color = theme.text_primary;
                    }
                    let style = centered(12.0, color, false).with_family(icon_font());
                    let mut buffer = [0u8; 4];
                    ctx.canvas
                        .draw_text(glyph.encode_utf8(&mut buffer), around, &style);
                }
                Kind::Toggle { on, .. } => {
                    radius = 12.0;
                    let (fill, edge, knob) = if *on {
                        (theme.accent, theme.accent, theme.on_accent)
                    } else {
                        (theme.surface_pressed, theme.stroke, theme.text_secondary)
                    };
                    ctx.canvas.fill_rounded_rect(self.bounds, 12.0, fill);
                    let inside =
                        Rect::new(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                    ctx.canvas.draw_rounded_rect(inside, 11.5, edge, 1.0);
                    let x = if *on { b.right - 12.0 } else { b.left + 12.0 };
                    ctx.canvas
                        .fill_ellipse(x, (b.top + b.bottom) / 2.0, 8.0, 8.0, knob);
                }
                Kind::Radio { moves, danger } => {
                    let on = self.data.borrow().move_tasks == *moves;
                    let middle = (b.top + b.bottom) / 2.0;
                    let edge = if on {
                        theme.accent
                    } else {
                        theme.text_secondary
                    };
                    ctx.canvas
                        .fill_ellipse(b.left + 8.0, middle, 8.0, 8.0, edge);
                    ctx.canvas
                        .fill_ellipse(b.left + 8.0, middle, 6.5, 6.5, theme.surface);
                    if on {
                        ctx.canvas
                            .fill_ellipse(b.left + 8.0, middle, 4.0, 4.0, theme.accent);
                    }
                    let color = if *danger {
                        theme.overdue
                    } else {
                        theme.text_primary
                    };
                    let style = TextStyle::body(13.0, color)
                        .with_vertical_center(true)
                        .with_ellipsis(false);
                    let text = Rect::new(b.left + 22.0, b.top, b.right + 1.0, b.bottom);
                    ctx.canvas.draw_text(&self.name, text, &style);
                }
                Kind::Swatch { hex, color } => {
                    radius = 14.0;
                    let x = (b.left + b.right) / 2.0;
                    let y = (b.top + b.bottom) / 2.0;
                    if self.data.borrow().picked.eq_ignore_ascii_case(hex) {
                        // A 2 px ring in the text colour, fainter with the pointer on it.
                        let faint = if hover { 0.6 } else { 1.0 };
                        let ring =
                            Rect::new(b.left + 1.0, b.top + 1.0, b.right - 1.0, b.bottom - 1.0);
                        ctx.with_opacity(faint, self.bounds, |ctx| {
                            ctx.canvas
                                .draw_rounded_rect(ring, 13.0, ctx.theme.text_primary, 2.0);
                        });
                    }
                    ctx.canvas.fill_ellipse(x, y, 10.0, 10.0, *color);
                }
                Kind::Segment { on, .. } => {
                    radius = 9.0;
                    around = Rect::new(b.left, b.top, b.right - 4.0, b.bottom);
                    let (fill, text) = if *on {
                        (theme.accent_soft, theme.text_primary)
                    } else {
                        (theme.surface_pressed, theme.text_secondary)
                    };
                    ctx.canvas.fill_rounded_rect(around, 9.0, fill);
                    if *on {
                        let inside = Rect::new(
                            around.left + 0.5,
                            around.top + 0.5,
                            around.right - 0.5,
                            around.bottom - 0.5,
                        );
                        ctx.canvas.draw_rounded_rect(inside, 8.5, theme.accent, 1.0);
                    }
                    let option = self
                        .name
                        .split_once(": ")
                        .map_or(self.name.as_str(), |p| p.1);
                    ctx.canvas
                        .draw_text(option, around, &centered(12.0, text, false));
                }
                Kind::Nav { on, .. } => {
                    radius = 9.0;
                    around = Rect::new(b.left, b.top, b.right, b.bottom - 2.0);
                    if *on {
                        ctx.canvas
                            .fill_rounded_rect(around, 9.0, theme.surface_pressed);
                        let middle = (around.top + around.bottom) / 2.0;
                        let bar = Rect::from_xywh(around.left + 4.0, middle - 8.0, 3.0, 16.0);
                        ctx.canvas.fill_rounded_rect(bar, 1.5, theme.accent);
                    } else if hover {
                        ctx.canvas
                            .fill_rounded_rect(around, 9.0, theme.surface_raised);
                    }
                    let color = if *on {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    };
                    let style = TextStyle::body(13.0, color).with_vertical_center(true);
                    ctx.canvas.draw_text(
                        &self.name,
                        Rect::new(
                            around.left + 18.0,
                            around.top,
                            around.right - 8.0,
                            around.bottom,
                        ),
                        &style,
                    );
                }
                Kind::Slider {
                    value, min, max, ..
                } => {
                    radius = 11.0;
                    self.paint_slider(ctx, *value, *min, *max);
                }
                Kind::Combo { text, .. } => {
                    radius = 10.0;
                    ctx.canvas
                        .fill_rounded_rect(self.bounds, 10.0, theme.surface_pressed);
                    let inside =
                        Rect::new(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                    ctx.canvas.draw_rounded_rect(inside, 9.5, theme.stroke, 1.0);
                    let style =
                        TextStyle::body(13.0, theme.text_primary).with_vertical_center(true);
                    ctx.canvas.draw_text(
                        text,
                        Rect::new(b.left + 12.0, b.top, b.right - 30.0, b.bottom),
                        &style,
                    );
                    let chevron =
                        centered(10.0, theme.text_secondary, false).with_family(icon_font());
                    ctx.canvas.draw_text(
                        "\u{E70D}",
                        Rect::new(b.right - 24.0, b.top, b.right - 8.0, b.bottom),
                        &chevron,
                    );
                }
                Kind::Hotkey { text } => {
                    radius = 10.0;
                    let capturing = ctx.is_focused(self.id);
                    ctx.canvas
                        .fill_rounded_rect(self.bounds, 10.0, theme.surface_pressed);
                    let inside =
                        Rect::new(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                    let edge = if capturing {
                        theme.accent
                    } else {
                        theme.stroke
                    };
                    ctx.canvas.draw_rounded_rect(inside, 9.5, edge, 1.0);
                    let (shown, color) = if capturing {
                        ("Press keys...", theme.accent)
                    } else {
                        (text.as_str(), theme.text_primary)
                    };
                    ctx.canvas
                        .draw_text(shown, self.bounds, &centered(13.0, color, true));
                }
            }
            // The shortcut box has its own look for the keyboard.
            if ring && !matches!(self.kind, Kind::Hotkey { .. }) {
                let edge = Rect::new(
                    around.left - 1.0,
                    around.top - 1.0,
                    around.right + 1.0,
                    around.bottom + 1.0,
                );
                ctx.canvas
                    .draw_rounded_rect(edge, radius + 1.0, theme.accent, 2.0);
            }
        });
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let role = match self.kind {
            Kind::Push { .. } | Kind::Glyph { .. } => Role::Button,
            Kind::Toggle { .. } => Role::CheckBox,
            Kind::Segment { .. } | Kind::Nav { .. } => Role::RadioButton,
            Kind::Slider { .. } => Role::Slider,
            Kind::Combo { .. } => Role::ComboBox,
            // Takes the keyboard when pressed.
            Kind::Hotkey { .. } => Role::Button,
            Kind::Radio { .. } => Role::RadioButton,
            Kind::Swatch { .. } => Role::Button,
        };
        let mut node = AccessNode::new(self.id, role, self.name.as_str(), self.bounds);
        node.enabled = self.enabled;
        match &self.kind {
            Kind::Toggle { on, .. } => node.toggled = Some(*on),
            Kind::Segment { on, .. } | Kind::Nav { on, .. } => {
                node.toggled = Some(*on);
                node.selected = Some(*on);
            }
            Kind::Slider {
                value,
                min,
                max,
                small,
                ..
            } => node.range = Some([*value, *min, *max, *small]),
            Kind::Combo { text, .. } => node.value = Some(text.clone()),
            Kind::Hotkey { text } => node.help.clone_from(text),
            Kind::Radio { moves, .. } => {
                let on = self.data.borrow().move_tasks == *moves;
                node.toggled = Some(on);
                node.selected = Some(on);
            }
            _ => {}
        }
        out.push(node);
    }

    fn on_event(&mut self, event: &Event, _ctx: &mut EventCtx<'_>) -> EventResponse {
        if !self.enabled {
            return EventResponse::IGNORED;
        }
        match *event {
            Event::MouseMove { x, .. } => {
                if self.data.borrow().dragging == Some(self.id) {
                    self.slide_to(x);
                }
                EventResponse::REPAINT
            }
            Event::MouseLeave => EventResponse::REPAINT,
            Event::MouseDown {
                button: MouseButton::Left,
                x,
                ..
            }
            | Event::MouseDoubleClick {
                button: MouseButton::Left,
                x,
                ..
            } => {
                self.data.borrow_mut().pressed = Some(self.id);
                if matches!(self.kind, Kind::Slider { .. }) {
                    self.data.borrow_mut().dragging = Some(self.id);
                    self.slide_to(x);
                    return EventResponse::REPAINT
                        .with_focus(self.id)
                        .with_capture(self.id);
                }
                EventResponse::REPAINT
            }
            Event::MouseUp {
                button: MouseButton::Left,
                x,
                y,
                ..
            } => {
                let was = self.data.borrow_mut().pressed.take();
                if self.data.borrow_mut().dragging.take() == Some(self.id) {
                    return EventResponse::REPAINT.with_release_capture();
                }
                if was == Some(self.id) && self.bounds.contains(x, y) {
                    self.activate();
                }
                EventResponse::REPAINT
            }
            Event::KeyDown { vk, .. } => self.key(vk, event),
            Event::FocusGained => {
                if matches!(self.kind, Kind::Hotkey { .. }) {
                    self.data.borrow_mut().hint.clear();
                }
                EventResponse::REPAINT
            }
            Event::FocusLost => EventResponse::REPAINT,
            _ => EventResponse::IGNORED,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Where a pointer event happened.
pub fn point(event: &Event) -> Option<(f32, f32)> {
    match *event {
        Event::MouseMove { x, y }
        | Event::MouseDown { x, y, .. }
        | Event::MouseDoubleClick { x, y, .. }
        | Event::MouseUp { x, y, .. } => Some((x, y)),
        _ => None,
    }
}

/// A child only gets the pointer events that happened over it.
pub(crate) fn forward(
    child: &mut dyn Widget,
    event: &Event,
    ctx: &mut EventCtx<'_>,
) -> EventResponse {
    match point(event) {
        Some((x, y)) if child.bounds().contains(x, y) => child.on_event(event, ctx),
        _ => EventResponse::IGNORED,
    }
}

/// Forwards everything a container must to its one child.
macro_rules! forward_to_child {
    () => {
        fn access(&self, out: &mut Vec<AccessNode>) {
            self.child.access(out);
        }

        fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
            self.bounds
                .contains(x, y)
                .then(|| self.child.hit_test(x, y).unwrap_or(self.id))
        }

        fn cursor(&self, x: f32, y: f32) -> CursorKind {
            if self.child.bounds().contains(x, y) {
                self.child.cursor(x, y)
            } else {
                CursorKind::Arrow
            }
        }

        fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
            if self.child.bounds().contains(x, y) {
                self.child.tooltip(x, y)
            } else {
                None
            }
        }

        fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
            self.child.collect_focusable(out);
        }

        fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
            forward(self.child.as_mut(), event, ctx)
        }

        fn dispatch_to(
            &mut self,
            target: WidgetId,
            event: &Event,
            ctx: &mut EventCtx<'_>,
        ) -> Option<EventResponse> {
            self.child.dispatch_to(target, event, ctx)
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}

/// `SettingsCard`: the raised background, the border and the padding around its rows.
pub struct Card {
    id: WidgetId,
    child: Box<dyn Widget>,
    pad: (f32, f32),
    bounds: Rect,
}

impl Card {
    pub fn new(child: Box<dyn Widget>, pad_x: f32, pad_y: f32) -> Self {
        Self {
            id: WidgetId::next(),
            child,
            pad: (pad_x, pad_y),
            bounds: Rect::default(),
        }
    }

    fn extra(&self) -> (f32, f32) {
        ((self.pad.0 + 1.0) * 2.0, (self.pad.1 + 1.0) * 2.0)
    }
}

impl Widget for Card {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let (x, y) = self.extra();
        let width = (constraints.max_width - x).max(0.0);
        let size = self.child.measure(Constraints {
            min_width: width,
            min_height: 0.0,
            max_width: width,
            max_height: f32::INFINITY,
        });
        constraints.constrain(Size::new(width + x, size.height + y))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let (x, y) = (self.pad.0 + 1.0, self.pad.1 + 1.0);
        self.child.arrange(Rect::new(
            bounds.left + x,
            bounds.top + y,
            bounds.right - x,
            bounds.bottom - y,
        ));
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let b = self.bounds;
        ctx.canvas
            .fill_rounded_rect(b, 12.0, ctx.theme.surface_raised);
        let edge = Rect::new(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
        ctx.canvas
            .draw_rounded_rect(edge, 11.5, ctx.theme.stroke, 1.0);
        self.child.paint(ctx);
    }

    forward_to_child!();
}

/// `SettingRow`: title and description on the left, the control on the right, 10 px above and below.
pub struct Row {
    id: WidgetId,
    text: Box<dyn Widget>,
    child: Box<dyn Widget>,
    control: Size,
    words: Size,
    bounds: Rect,
}

impl Row {
    pub fn new(text: Box<dyn Widget>, control: Box<dyn Widget>) -> Self {
        Self {
            id: WidgetId::next(),
            text,
            child: control,
            control: Size::new(0.0, 0.0),
            words: Size::new(0.0, 0.0),
            bounds: Rect::default(),
        }
    }
}

impl Widget for Row {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        self.control = self.child.measure(Constraints {
            min_width: 0.0,
            min_height: 0.0,
            max_width: f32::INFINITY,
            max_height: f32::INFINITY,
        });
        let width = constraints.max_width;
        let room = (width - self.control.width - 16.0).max(60.0);
        self.words = self.text.measure(Constraints {
            min_width: room,
            min_height: 0.0,
            max_width: room,
            max_height: f32::INFINITY,
        });
        let height = self.control.height.max(self.words.height) + 20.0;
        constraints.constrain(Size::new(width, height))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        self.text.arrange(Rect::from_xywh(
            bounds.left,
            middle - self.words.height / 2.0,
            (bounds.width() - self.control.width - 16.0).max(60.0),
            self.words.height,
        ));
        self.child.arrange(Rect::from_xywh(
            bounds.right - self.control.width,
            (middle - self.control.height / 2.0).round(),
            self.control.width,
            self.control.height,
        ));
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        self.text.paint(ctx);
        self.child.paint(ctx);
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        self.text.access(out);
        self.child.access(out);
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.bounds
            .contains(x, y)
            .then(|| self.child.hit_test(x, y).unwrap_or(self.id))
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        if self.child.bounds().contains(x, y) {
            self.child.cursor(x, y)
        } else {
            CursorKind::Arrow
        }
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        self.child.collect_focusable(out);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        forward(self.child.as_mut(), event, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.child.dispatch_to(target, event, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A 1 px line (`CardDivider`), or a small dot of a list's colour.
pub struct Line {
    id: WidgetId,
    bounds: Rect,
}

impl Line {
    pub fn new() -> Self {
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
        }
    }
}

impl Widget for Line {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(0.0, 1.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        ctx.canvas.fill_rect(self.bounds, ctx.theme.stroke);
    }

    fn hit_test(&self, _x: f32, _y: f32) -> Option<WidgetId> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// `Ellipse Width="12" Margin="8,0,12,0"` of a list row.
pub struct Dot {
    id: WidgetId,
    color: Color,
    bounds: Rect,
}

impl Dot {
    pub fn new(color: Color) -> Self {
        Self {
            id: WidgetId::next(),
            color,
            bounds: Rect::default(),
        }
    }
}

impl Widget for Dot {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(32.0, 12.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let middle = (self.bounds.top + self.bounds.bottom) / 2.0;
        ctx.canvas
            .fill_ellipse(self.bounds.left + 14.0, middle, 6.0, 6.0, self.color);
    }

    fn hit_test(&self, _x: f32, _y: f32) -> Option<WidgetId> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The accent-tinted strip with the Undo button (`Island.HasUndo`).
pub struct Banner {
    id: WidgetId,
    child: Box<dyn Widget>,
    bounds: Rect,
}

impl Banner {
    pub fn new(child: Box<dyn Widget>) -> Self {
        Self {
            id: WidgetId::next(),
            child,
            bounds: Rect::default(),
        }
    }
}

impl Widget for Banner {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let width = constraints.max_width;
        let size = self.child.measure(Constraints {
            min_width: (width - 24.0).max(0.0),
            min_height: 0.0,
            max_width: (width - 24.0).max(0.0),
            max_height: f32::INFINITY,
        });
        constraints.constrain(Size::new(width, size.height + 16.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.child.arrange(Rect::new(
            bounds.left + 12.0,
            bounds.top + 8.0,
            bounds.right - 12.0,
            bounds.bottom - 8.0,
        ));
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        ctx.canvas
            .fill_rounded_rect(self.bounds, 10.0, ctx.theme.accent_soft);
        self.child.paint(ctx);
    }

    forward_to_child!();
}
