//! Every button style of `Themes/*.xaml` as one widget, plus `RoundCheck` and `PriorityChip`.
//!
//! A click counts when the left button is released over the widget it went down on, or on Space or Enter. The widget
//! only reports the [`ActionId`]; the window reads it from the host after the event.

use std::any::Any;
use std::sync::OnceLock;

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_SPACE};

use crate::access::{AccessNode, Role};
use crate::graphics::{Color, Rect};
use crate::text::{TextAlign, TextStyle, measure_text};
use crate::theme::{ICON_FONTS, Theme, argb, mascot, rgb};
use crate::widget::{
    ActionId, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};
use crate::window::{CursorKind, MouseButton};

/// The installed icon font (`IconFont`).
pub fn icon_font() -> &'static str {
    static FONT: OnceLock<&'static str> = OnceLock::new();
    FONT.get_or_init(|| crate::text::installed_font(&ICON_FONTS))
}

/// The XAML style a button has; the names are the XAML keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    Icon,
    SmallIcon,
    Pill,
    PillPrimary,
    PrimaryRound,
    Bare,
    Text,
    PrimaryText,
    DangerText,
    /// `LinkButton` of the panel.
    Link,
    ChoiceChip,
    Swatch,
    Day,
    Segment,
    ListChip,
    ListDropdown,
    ListMenuItem,
}

/// `Tag` of a day cell of the calendar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DayKind {
    #[default]
    Normal,
    Other,
    Today,
    Selected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub hover: bool,
    pub pressed: bool,
    pub focused: bool,
    pub disabled: bool,
    pub selected: bool,
    pub day: DayKind,
}

/// The colours of one state. `opacity` is for the whole button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub fill: Color,
    pub text: Color,
    pub border: Color,
    pub opacity: f32,
}

const CLEAR: Color = argb(0, 0, 0, 0);

/// The triggers of each style, in the order the XAML has them (a later one wins).
pub fn look(style: ButtonStyle, s: State, t: &Theme, soft: Color, strong: Color) -> Look {
    use ButtonStyle as B;
    let mut l = Look {
        fill: CLEAR,
        text: t.text_primary,
        border: CLEAR,
        opacity: 1.0,
    };
    let hover = s.hover && !s.disabled;
    let pressed = s.pressed && !s.disabled;
    match style {
        B::Icon | B::SmallIcon => {
            l.text = t.text_secondary;
            if hover {
                l.fill = if style == B::Icon {
                    t.surface_raised
                } else {
                    t.surface_pressed
                };
                l.text = t.text_primary;
            }
            if pressed && style == B::Icon {
                l.fill = t.surface_pressed;
            }
            if s.disabled {
                l.opacity = if style == B::Icon { 0.35 } else { 0.3 };
            }
        }
        B::Pill => {
            l.text = mascot::ISLAND_TEXT;
            l.fill = argb(if hover { 0x40 } else { 0x26 }, 255, 255, 255);
            if pressed {
                l.opacity = 0.8;
            }
        }
        B::PillPrimary => {
            l.text = t.on_accent;
            l.fill = t.accent;
            if hover {
                l.opacity = 0.88;
            }
            if pressed {
                l.opacity = 0.7;
            }
        }
        B::PrimaryRound => {
            l.text = t.on_accent;
            l.fill = if pressed {
                t.accent_pressed
            } else if hover {
                t.accent_hover
            } else {
                t.accent
            };
        }
        B::Bare => {
            if hover {
                l.opacity = 0.85;
            }
        }
        B::Text | B::PrimaryText | B::DangerText | B::Link => {
            (l.fill, l.text) = match style {
                B::PrimaryText => (t.accent, t.on_accent),
                B::DangerText => (t.overdue, rgb(255, 255, 255)),
                B::Link => (CLEAR, t.accent),
                _ => (t.surface_raised, t.text_primary),
            };
            if hover {
                l.opacity = 0.88;
            }
            if pressed {
                l.opacity = 0.72;
            }
            if s.disabled {
                l.opacity = 0.4;
            }
        }
        B::ChoiceChip => {
            l.text = t.text_secondary;
            l.fill = t.surface_raised;
            if s.selected {
                (l.fill, l.text, l.border) = (t.accent_soft, t.text_primary, t.accent);
            }
            if hover {
                l.opacity = 0.85;
            }
        }
        B::Swatch => {
            l.fill = soft;
            if s.selected {
                l.border = t.text_primary;
            }
        }
        B::Day => {
            if hover {
                l.fill = t.surface_pressed;
            }
            match s.day {
                DayKind::Normal => {}
                DayKind::Other => l.text = t.text_tertiary,
                DayKind::Today => l.border = t.accent,
                DayKind::Selected => (l.fill, l.text) = (t.accent, t.on_accent),
            }
        }
        B::Segment => {
            l.text = if hover || s.selected {
                t.text_primary
            } else {
                t.text_secondary
            };
        }
        B::ListChip => {
            l.fill = if hover {
                t.surface_pressed
            } else {
                t.surface_raised
            };
            if s.selected {
                (l.fill, l.border) = (soft, strong);
            }
        }
        B::ListDropdown => {
            l.fill = if hover {
                t.surface_pressed
            } else {
                t.surface_raised
            };
            l.border = t.stroke;
        }
        B::ListMenuItem => {
            if s.selected {
                l.fill = soft;
            }
            if hover || s.focused {
                l.fill = t.surface_pressed;
            }
        }
    }
    l
}

/// A piece of a button's content, laid out left to right.
#[derive(Clone, Debug)]
pub enum Part {
    /// A colour dot of this size; `gap` follows it.
    Dot { color: Color, size: f32, gap: f32 },
    /// Text in the button's colour, or `secondary` text. `fill` takes the width the others leave.
    Text {
        text: String,
        secondary: bool,
        gap: f32,
        max_width: f32,
        fill: bool,
    },
    /// A character of the icon font in a box `width` wide.
    Icon {
        glyph: char,
        size: f32,
        width: f32,
        secondary: bool,
    },
}

impl Part {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            secondary: false,
            gap: 0.0,
            max_width: f32::INFINITY,
            fill: false,
        }
    }
}

/// Sizes of a style: height, width (when fixed), padding left and right, corner radius, font size, semi-bold, gap to
/// the next one (the XAML margin, for the owner's layout).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub width: Option<f32>,
    pub height: f32,
    pub pad: (f32, f32),
    pub radius: f32,
    pub font: f32,
    pub semi_bold: bool,
}

pub fn metrics(style: ButtonStyle) -> Metrics {
    use ButtonStyle as B;
    let m = |width, height, pad, radius, font, semi_bold| Metrics {
        width,
        height,
        pad,
        radius,
        font,
        semi_bold,
    };
    match style {
        B::Icon => m(Some(32.0), 32.0, (0.0, 0.0), 8.0, 14.0, false),
        B::SmallIcon => m(Some(30.0), 30.0, (0.0, 0.0), 8.0, 12.0, false),
        B::Pill | B::PillPrimary => m(None, 30.0, (12.0, 12.0), 15.0, 12.0, true),
        B::PrimaryRound => m(Some(36.0), 36.0, (0.0, 0.0), 18.0, 14.0, false),
        B::Bare => m(None, 0.0, (0.0, 0.0), 0.0, 13.0, false),
        B::Text | B::PrimaryText | B::DangerText => m(None, 32.0, (16.0, 16.0), 10.0, 13.0, true),
        B::Link => m(None, 28.0, (10.0, 10.0), 10.0, 13.0, true),
        // The 1 px border is inside the padding box in WPF: it adds to the width.
        B::ChoiceChip => m(None, 28.0, (11.0, 11.0), 14.0, 12.0, false),
        B::Swatch => m(Some(28.0), 28.0, (0.0, 0.0), 14.0, 12.0, false),
        B::Day => m(Some(34.0), 30.0, (0.0, 0.0), 8.0, 12.0, false),
        B::Segment => m(None, 28.0, (0.0, 0.0), 8.0, 12.0, false),
        B::ListChip => m(None, 28.0, (11.0, 11.0), 14.0, 12.0, false),
        B::ListDropdown => m(None, 32.0, (13.0, 11.0), 10.0, 13.0, false),
        B::ListMenuItem => m(None, 32.0, (10.0, 6.0), 8.0, 13.0, false),
    }
}

pub struct Button {
    id: WidgetId,
    style: ButtonStyle,
    action: ActionId,
    parts: Vec<Part>,
    child: Option<Box<dyn Widget>>,
    /// Spoken by screen readers; the first text of the content when empty.
    name: String,
    tooltip: Option<String>,
    size: (Option<f32>, Option<f32>),
    font: Option<f32>,
    pad: Option<f32>,
    /// `FontWeight="Normal"` on a style that is semibold.
    regular: bool,
    soft: Color,
    strong: Color,
    selected: bool,
    day: DayKind,
    enabled: bool,
    focusable: bool,
    /// Buttons of one radio group move the focus between them with the arrow keys.
    group: Option<u32>,
    pressed: bool,
    bounds: Rect,
}

impl Button {
    pub fn new(style: ButtonStyle, action: ActionId) -> Self {
        Self {
            id: WidgetId::next(),
            style,
            action,
            parts: Vec::new(),
            child: None,
            name: String::new(),
            tooltip: None,
            size: (None, None),
            font: None,
            pad: None,
            regular: false,
            soft: CLEAR,
            strong: CLEAR,
            selected: false,
            day: DayKind::Normal,
            enabled: true,
            focusable: !matches!(style, ButtonStyle::Pill | ButtonStyle::PillPrimary),
            group: None,
            pressed: false,
            bounds: Rect::default(),
        }
    }

    /// Keeps the id of the button this one replaces, so the keyboard stays on it.
    pub fn with_id(mut self, id: WidgetId) -> Self {
        self.id = id;
        self
    }

    pub fn regular(mut self) -> Self {
        self.regular = true;
        self
    }

    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.parts = vec![Part::text(text)];
        self
    }

    pub fn icon(mut self, glyph: char) -> Self {
        let size = self.font.unwrap_or(metrics(self.style).font);
        self.parts = vec![Part::Icon {
            glyph,
            size,
            width: size,
            secondary: false,
        }];
        self
    }

    pub fn parts(mut self, parts: Vec<Part>) -> Self {
        self.parts = parts;
        self
    }

    /// For `Bare`: the widget inside (a priority chip, a list chip).
    pub fn child(mut self, child: Box<dyn Widget>) -> Self {
        self.child = Some(child);
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn tooltip_text(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn size(mut self, width: Option<f32>, height: Option<f32>) -> Self {
        self.size = (width, height);
        self
    }

    /// `Padding` left and right, when it is not the style's.
    pub fn padding(mut self, side: f32) -> Self {
        self.pad = Some(side);
        self
    }

    fn pads(&self) -> (f32, f32) {
        self.pad
            .map_or(metrics(self.style).pad, |side| (side, side))
    }

    /// Before [`Button::icon`].
    pub fn font_size(mut self, size: f32) -> Self {
        self.font = Some(size);
        self
    }

    /// `ColorBrush` and `SoftBrush` of a list; a swatch is filled with `strong`.
    pub fn colors(mut self, strong: Color, soft: Color) -> Self {
        (self.strong, self.soft) = (strong, soft);
        if self.style == ButtonStyle::Swatch {
            self.soft = strong;
        }
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn day(mut self, day: DayKind) -> Self {
        self.day = day;
        self
    }

    pub fn group(mut self, group: u32) -> Self {
        self.group = Some(group);
        self
    }

    pub fn focus_stop(mut self, on: bool) -> Self {
        self.focusable = on;
        self
    }

    pub fn enabled_if(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    pub fn set_selected(&mut self, on: bool) {
        self.selected = on;
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        self.pressed &= on;
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn action(&self) -> ActionId {
        self.action
    }

    fn state(&self, hover: bool, focused: bool) -> State {
        State {
            hover,
            pressed: self.pressed && hover,
            focused,
            disabled: !self.enabled,
            selected: self.selected,
            day: self.day,
        }
    }

    fn spoken(&self) -> &str {
        if !self.name.is_empty() {
            return &self.name;
        }
        self.parts
            .iter()
            .find_map(|p| match p {
                Part::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .or(self.tooltip.as_deref())
            .unwrap_or("")
    }

    fn text_style(&self, color: Color) -> TextStyle {
        let m = metrics(self.style);
        // A selected segment is semi-bold.
        let bold =
            (m.semi_bold && !self.regular) || (self.style == ButtonStyle::Segment && self.selected);
        TextStyle::body(self.font.unwrap_or(m.font), color)
            .with_semi_bold(bold)
            .with_vertical_center(true)
    }

    /// The width of each part; `room` is what a filling text may take.
    fn part_widths(&self, room: f32) -> Vec<(f32, f32)> {
        let style = self.text_style(Color::WHITE).with_ellipsis(false);
        let mut widths: Vec<(f32, f32)> = self
            .parts
            .iter()
            .map(|p| match p {
                Part::Dot { size, gap, .. } => (*size, *gap),
                Part::Icon { width, .. } => (*width, 0.0),
                Part::Text {
                    text,
                    gap,
                    max_width,
                    fill,
                    ..
                } => {
                    let w = if *fill {
                        0.0
                    } else {
                        measure_text(text, 4000.0, 40.0, &style)
                            .width
                            .ceil()
                            .min(*max_width)
                    };
                    (w, *gap)
                }
            })
            .collect();
        let used: f32 = widths.iter().map(|(w, g)| w + g).sum();
        for (i, p) in self.parts.iter().enumerate() {
            if matches!(p, Part::Text { fill: true, .. }) {
                widths[i].0 = (room - used).max(0.0);
            }
        }
        widths
    }

    fn paint_parts(&self, ctx: &mut PaintCtx<'_, '_>, text: Color, secondary: Color) {
        let pad = self.pads();
        let room = self.bounds.width() - pad.0 - pad.1;
        let widths = self.part_widths(room);
        let total: f32 = widths.iter().map(|(w, g)| w + g).sum();
        let stretched = matches!(
            self.style,
            ButtonStyle::ListDropdown | ButtonStyle::ListMenuItem
        );
        let mut x = if stretched {
            self.bounds.left + pad.0
        } else {
            self.bounds.left + pad.0 + ((room - total) / 2.0).max(0.0)
        };
        let (top, height) = (self.bounds.top, self.bounds.height());
        for (part, (width, gap)) in self.parts.iter().zip(widths) {
            match part {
                Part::Dot { color, size, .. } => {
                    let r = size / 2.0;
                    ctx.canvas
                        .fill_ellipse(x + r, top + height / 2.0, r, r, *color);
                }
                Part::Text {
                    text: s,
                    secondary: dim,
                    ..
                } => {
                    let style = self.text_style(if *dim { secondary } else { text });
                    ctx.canvas
                        .draw_text(s, Rect::from_xywh(x, top, width + 1.0, height), &style);
                }
                Part::Icon {
                    glyph,
                    size,
                    secondary: dim,
                    ..
                } => {
                    let color = if *dim { secondary } else { text };
                    let style = TextStyle::body(*size, color)
                        .with_family(icon_font())
                        .with_align(TextAlign::Center)
                        .with_vertical_center(true)
                        .with_ellipsis(false);
                    let mut buffer = [0u8; 4];
                    ctx.canvas.draw_text(
                        glyph.encode_utf8(&mut buffer),
                        Rect::from_xywh(x - 2.0, top, width + 4.0, height),
                        &style,
                    );
                }
            }
            x += width + gap;
        }
    }
}

impl Widget for Button {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn enabled(&self) -> bool {
        self.enabled
    }

    fn focusable(&self) -> bool {
        self.enabled && self.focusable
    }

    fn group(&self) -> Option<u32> {
        self.group
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let m = metrics(self.style);
        if let Some(child) = &mut self.child {
            return child.measure(constraints);
        }
        let pad = self.pads();
        let content: f32 = self.part_widths(0.0).iter().map(|(w, g)| w + g).sum();
        let width = self.size.0.or(m.width).unwrap_or(content + pad.0 + pad.1);
        constraints.constrain(Size::new(width, self.size.1.unwrap_or(m.height)))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        if let Some(child) = &mut self.child {
            child.arrange(bounds);
        }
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
        self.tooltip.as_deref()
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let role = match self.style {
            ButtonStyle::Segment => Role::RadioButton,
            _ => Role::Button,
        };
        let mut node = AccessNode::new(self.id, role, self.spoken(), self.bounds);
        node.enabled = self.enabled;
        if role == Role::RadioButton {
            node.toggled = Some(self.selected);
        }
        node.help = self.tooltip.clone().unwrap_or_default();
        out.push(node);
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let hover = ctx.is_hovered(self.id);
        let mut state = self.state(hover, ctx.is_focused(self.id));
        state.disabled |= ctx.disabled;
        let l = look(self.style, state, ctx.theme, self.soft, self.strong);
        let secondary = ctx.theme.text_secondary;
        let b = self.bounds;
        let m = metrics(self.style);
        let ring = ctx.focus_ring(self.id);
        let bounds = Rect::new(b.left - 4.0, b.top - 4.0, b.right + 4.0, b.bottom + 4.0);
        ctx.with_opacity(l.opacity, bounds, |ctx| {
            if let Some(child) = &self.child {
                child.paint(ctx);
            } else if self.style == ButtonStyle::Swatch {
                let (cx, cy) = (b.left + b.width() / 2.0, b.top + b.height() / 2.0);
                if l.border.a > 0.0 {
                    // Hover fades the ring only.
                    let ring_color = if hover { fade(l.border, 0.6) } else { l.border };
                    let r = b.width() / 2.0 - 1.0;
                    ctx.canvas.draw_ellipse(cx, cy, r, r, 2.0, ring_color);
                }
                let r = b.width() / 2.0 - 4.0;
                ctx.canvas.fill_ellipse(cx, cy, r, r, l.fill);
            } else {
                // A day cell has a 1 px margin inside its 34 x 30.
                let box_ = if self.style == ButtonStyle::Day {
                    Rect::new(b.left + 1.0, b.top + 1.0, b.right - 1.0, b.bottom - 1.0)
                } else {
                    b
                };
                if l.fill.a > 0.0 {
                    ctx.canvas.fill_rounded_rect(box_, m.radius, l.fill);
                }
                if l.border.a > 0.0 {
                    let inner = Rect::new(
                        box_.left + 0.5,
                        box_.top + 0.5,
                        box_.right - 0.5,
                        box_.bottom - 0.5,
                    );
                    ctx.canvas
                        .draw_rounded_rect(inner, m.radius - 0.5, l.border, 1.0);
                }
                self.paint_parts(ctx, l.text, secondary);
            }
        });
        if ring {
            paint_focus_ring(ctx, b);
        }
    }

    fn on_event(&mut self, event: &Event, _ctx: &mut EventCtx<'_>) -> EventResponse {
        if !self.enabled {
            return EventResponse::IGNORED;
        }
        match *event {
            Event::MouseDown {
                button: MouseButton::Left,
                ..
            }
            | Event::MouseDoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                self.pressed = true;
                let response = EventResponse::REPAINT.with_capture(self.id);
                if self.focusable {
                    response.with_focus(self.id)
                } else {
                    response
                }
            }
            Event::MouseUp {
                button: MouseButton::Left,
                x,
                y,
                ..
            } if self.pressed => {
                self.pressed = false;
                let mut response = EventResponse::REPAINT.with_release_capture();
                if self.bounds.contains(x, y) {
                    response.clicked = Some(self.action);
                }
                response
            }
            Event::MouseLeave => EventResponse::IGNORED.with_repaint(),
            // A segment is a radio button: Space checks it, Enter does not.
            Event::KeyDown { vk, .. }
                if vk == u32::from(VK_SPACE.0)
                    || (vk == u32::from(VK_RETURN.0) && self.style != ButtonStyle::Segment) =>
            {
                let mut response = EventResponse::REPAINT;
                response.clicked = Some(self.action);
                response
            }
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

fn fade(c: Color, by: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * by)
}

/// `AccentFocusVisual`: a 2 px accent border 2 px outside the control, corner radius 10.
pub(crate) fn paint_focus_ring(ctx: &mut PaintCtx<'_, '_>, b: Rect) {
    let ring = Rect::new(b.left - 1.0, b.top - 1.0, b.right + 1.0, b.bottom + 1.0);
    ctx.canvas
        .draw_rounded_rect(ring, 9.0, ctx.theme.accent, 2.0);
}

/// `RoundCheck`: a 20 px ring; accent fill and a white tick when done.
pub struct RoundCheck {
    id: WidgetId,
    action: ActionId,
    name: String,
    checked: bool,
    /// How much of the "done" mark shows and how large it is; the row animates it.
    pub mark: f32,
    pressed: bool,
    bounds: Rect,
    /// Across; the steps of a task have smaller ones.
    size: f32,
}

impl RoundCheck {
    pub const SIZE: f32 = 20.0;

    pub fn new(action: ActionId, checked: bool, name: impl Into<String>) -> Self {
        Self {
            id: WidgetId::next(),
            action,
            name: name.into(),
            checked,
            mark: if checked { 1.0 } else { 0.0 },
            pressed: false,
            bounds: Rect::default(),
            size: Self::SIZE,
        }
    }

    pub fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, on: bool) {
        self.checked = on;
        self.mark = if on { 1.0 } else { 0.0 };
    }

    /// Ring colour and whether the accent mark shows.
    pub fn ring(&self, hover: bool, theme: &Theme) -> Color {
        if hover || self.checked {
            theme.accent
        } else {
            theme.text_tertiary
        }
    }
}

impl Widget for RoundCheck {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(self.size, self.size))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn cursor(&self, _x: f32, _y: f32) -> CursorKind {
        CursorKind::Hand
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let mut node = AccessNode::new(self.id, Role::CheckBox, self.name.as_str(), self.bounds);
        node.toggled = Some(self.checked);
        out.push(node);
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let b = self.bounds;
        let k = self.size / Self::SIZE;
        let (cx, cy) = (b.left + 10.0 * k, b.top + 10.0 * k);
        let ring = self.ring(ctx.is_hovered(self.id), ctx.theme);
        ctx.canvas
            .draw_ellipse(cx, cy, 9.25 * k, 9.25 * k, 1.5 * k, ring);
        if self.mark > 0.0 {
            let r = 10.0 * k * self.mark;
            ctx.canvas.fill_ellipse(cx, cy, r, r, ctx.theme.accent);
            let style = TextStyle::body(11.0 * k * self.mark, ctx.theme.on_accent)
                .with_family(icon_font())
                .with_align(TextAlign::Center)
                .with_vertical_center(true)
                .with_ellipsis(false);
            ctx.canvas.draw_text("\u{E73E}", b, &style);
        }
        if ctx.focus_ring(self.id) {
            paint_focus_ring(ctx, b);
        }
    }

    fn on_event(&mut self, event: &Event, _ctx: &mut EventCtx<'_>) -> EventResponse {
        match *event {
            Event::MouseDown {
                button: MouseButton::Left,
                ..
            } => {
                self.pressed = true;
                EventResponse::REPAINT
                    .with_capture(self.id)
                    .with_focus(self.id)
            }
            Event::MouseUp {
                button: MouseButton::Left,
                x,
                y,
                ..
            } if self.pressed => {
                self.pressed = false;
                let mut response = EventResponse::REPAINT.with_release_capture();
                if self.bounds.contains(x, y) {
                    response.clicked = Some(self.action);
                }
                response
            }
            Event::MouseLeave => EventResponse::IGNORED.with_repaint(),
            Event::KeyDown { vk, .. } if vk == u32::from(VK_SPACE.0) => {
                let mut response = EventResponse::REPAINT;
                response.clicked = Some(self.action);
                response
            }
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

/// `PriorityChip`: a dot and the word, never colour alone.
pub struct PriorityChip {
    id: WidgetId,
    /// "High", "Medium" or "Low", as the brain names them.
    priority: String,
    bounds: Rect,
}

impl PriorityChip {
    pub fn new(priority: impl Into<String>) -> Self {
        Self {
            id: WidgetId::next(),
            priority: priority.into(),
            bounds: Rect::default(),
        }
    }

    pub fn set(&mut self, priority: impl Into<String>) {
        self.priority = priority.into();
    }

    /// The word, the dot and text colour, and the background.
    pub fn colors<'a>(&'a self, theme: &Theme) -> (&'a str, Color, Color) {
        match self.priority.as_str() {
            "High" => ("High", theme.high_dot, theme.high_bg),
            "Low" => ("Low", theme.low_dot, theme.low_bg),
            _ => ("Medium", theme.medium_dot, theme.medium_bg),
        }
    }

    fn style(color: Color) -> TextStyle {
        TextStyle::body(12.0, color)
            .with_semi_bold(true)
            .with_vertical_center(true)
    }
}

impl Widget for PriorityChip {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let word = match self.priority.as_str() {
            "High" | "Low" => self.priority.as_str(),
            _ => "Medium",
        };
        let style = Self::style(Color::WHITE).with_ellipsis(false);
        let text = measure_text(word, 200.0, 24.0, &style).width.ceil();
        constraints.constrain(Size::new(9.0 + 6.0 + 6.0 + text + 10.0, 24.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let (word, dot, back) = self.colors(ctx.theme);
        let b = self.bounds;
        let cy = b.top + b.height() / 2.0;
        ctx.canvas.fill_rounded_rect(b, 12.0, back);
        ctx.canvas.fill_ellipse(b.left + 12.0, cy, 3.0, 3.0, dot);
        let text = Rect::new(b.left + 21.0, b.top, b.right - 9.0, b.bottom);
        ctx.canvas.draw_text(word, text, &Self::style(dot));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests;
