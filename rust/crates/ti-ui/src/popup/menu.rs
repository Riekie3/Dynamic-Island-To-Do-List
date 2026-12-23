//! The rows of a context menu (`ContextMenu`, `MenuItem`). Keys work as in a WPF menu: Up and Down wrap, Home, End,
//! Enter and Space choose, a letter goes to the next entry starting with it.

use std::any::Any;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_END, VK_HOME, VK_RETURN, VK_SPACE, VK_UP,
};

use crate::access::{AccessNode, Role};
use crate::graphics::{Color, Rect};
use crate::text::{TextStyle, measure_text};
use crate::widget::{
    ActionId, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};
use crate::window::{CursorKind, MouseButton};

const FONT: f32 = 13.0;
/// `Padding="10,7"`.
const PAD: (f32, f32) = (10.0, 7.0);
/// `MinWidth="170"` less the menu's padding and border.
const MIN_WIDTH: f32 = 160.0;
const SEPARATOR: f32 = 9.0;

#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub action: ActionId,
    pub label: String,
    pub enabled: bool,
    /// The choice in force, drawn in the accent colour (a drop-down's selected item).
    pub current: bool,
    /// What a screen reader hears, when that is not the label.
    pub name: Option<String>,
}

impl MenuEntry {
    pub fn new(action: ActionId, label: impl Into<String>) -> Self {
        Self {
            action,
            label: label.into(),
            name: None,
            enabled: true,
            current: false,
        }
    }

    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn current_if(mut self, on: bool) -> Self {
        self.current = on;
        self
    }

    pub fn enabled_if(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

pub struct MenuList {
    id: WidgetId,
    /// `None` is a separator line.
    entries: Vec<(Option<MenuEntry>, WidgetId)>,
    highlighted: Option<usize>,
    row_height: f32,
    bounds: Rect,
}

impl MenuList {
    pub fn new(entries: impl IntoIterator<Item = Option<MenuEntry>>) -> Self {
        let line = measure_text("Ag", 100.0, 100.0, &style(Color::WHITE)).height;
        Self {
            id: WidgetId::next(),
            entries: entries.into_iter().map(|e| (e, WidgetId::next())).collect(),
            highlighted: None,
            row_height: line + PAD.1 * 2.0,
            bounds: Rect::default(),
        }
    }

    pub fn highlighted(&self) -> Option<usize> {
        self.highlighted
    }

    fn height_of(&self, index: usize) -> f32 {
        if self.entries[index].0.is_some() {
            self.row_height
        } else {
            SEPARATOR
        }
    }

    pub fn row(&self, index: usize) -> Rect {
        let top: f32 = (0..index).map(|i| self.height_of(i)).sum();
        let b = self.bounds;
        Rect::from_xywh(b.left, b.top + top, b.width(), self.height_of(index))
    }

    fn row_at(&self, x: f32, y: f32) -> Option<usize> {
        (0..self.entries.len()).find(|&i| self.row(i).contains(x, y))
    }

    fn usable(&self, index: usize) -> bool {
        self.entries[index].0.as_ref().is_some_and(|e| e.enabled)
    }

    /// The next usable entry from the highlight in this direction, wrapping around.
    fn step(&self, forward: bool, from: Option<usize>) -> Option<usize> {
        let n = self.entries.len();
        let order: Vec<usize> = match (forward, from) {
            (true, Some(at)) => (1..=n).map(|k| (at + k) % n).collect(),
            (false, Some(at)) => (1..=n).map(|k| (at + n - k) % n).collect(),
            (true, None) => (0..n).collect(),
            (false, None) => (0..n).rev().collect(),
        };
        order.into_iter().find(|&i| self.usable(i))
    }

    fn highlight(&mut self, to: Option<usize>) -> EventResponse {
        self.highlighted = to;
        EventResponse::REPAINT
    }

    fn choose(&self) -> EventResponse {
        let mut response = EventResponse::HANDLED;
        response.clicked = self
            .highlighted
            .filter(|&i| self.usable(i))
            .and_then(|i| self.entries[i].0.as_ref())
            .map(|e| e.action);
        response
    }

    fn letter(&mut self, c: char) -> EventResponse {
        let want: Vec<char> = c.to_lowercase().collect();
        let n = self.entries.len();
        let start = self.highlighted.map_or(0, |i| i + 1);
        let found = (0..n).map(|k| (start + k) % n).find(|&i| {
            self.usable(i)
                && self.entries[i].0.as_ref().is_some_and(|e| {
                    e.label
                        .chars()
                        .next()
                        .is_some_and(|f| f.to_lowercase().eq(want.iter().copied()))
                })
        });
        match found {
            Some(i) => self.highlight(Some(i)),
            None => EventResponse::HANDLED,
        }
    }
}

fn style(color: Color) -> TextStyle {
    TextStyle::body(FONT, color).with_vertical_center(true)
}

impl Widget for MenuList {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let measured = style(Color::WHITE).with_ellipsis(false);
        let text = self
            .entries
            .iter()
            .filter_map(|(e, _)| e.as_ref())
            .map(|e| measure_text(&e.label, 1000.0, 40.0, &measured).width.ceil())
            .fold(0.0, f32::max);
        let height = (0..self.entries.len()).map(|i| self.height_of(i)).sum();
        constraints.constrain(Size::new((text + PAD.0 * 2.0).max(MIN_WIDTH), height))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn cursor(&self, _x: f32, _y: f32) -> CursorKind {
        CursorKind::Arrow
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        for (i, (entry, id)) in self.entries.iter().enumerate() {
            if let Some(entry) = entry {
                let mut node = AccessNode::new(
                    *id,
                    Role::MenuItem,
                    entry.name.as_deref().unwrap_or(&entry.label),
                    self.row(i),
                );
                node.enabled = entry.enabled;
                node.focused = self.highlighted == Some(i);
                out.push(node);
            }
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        for (i, (entry, _)) in self.entries.iter().enumerate() {
            let row = self.row(i);
            let Some(entry) = entry else {
                let y = row.top + row.height() / 2.0;
                ctx.canvas.fill_rect(
                    Rect::from_xywh(row.left + 4.0, y, row.width() - 8.0, 1.0),
                    ctx.theme.stroke,
                );
                continue;
            };
            if self.highlighted == Some(i) {
                ctx.canvas
                    .fill_rounded_rect(row, 6.0, ctx.theme.surface_raised);
            }
            let color = if entry.current {
                ctx.theme.accent
            } else {
                ctx.theme.text_primary
            };
            let color = if entry.enabled {
                color
            } else {
                color.with_alpha(color.a * 0.4)
            };
            let text = Rect::new(row.left + PAD.0, row.top, row.right - PAD.0, row.bottom);
            ctx.canvas.draw_text(&entry.label, text, &style(color));
        }
    }

    fn on_event(&mut self, event: &Event, _ctx: &mut EventCtx<'_>) -> EventResponse {
        match *event {
            Event::MouseMove { x, y } => {
                let over = self.row_at(x, y).filter(|&i| self.usable(i));
                if over == self.highlighted {
                    EventResponse::IGNORED
                } else {
                    self.highlight(over)
                }
            }
            // A WPF menu chooses when the button comes up, the right one too.
            Event::MouseUp { x, y, .. } => {
                let over = self.row_at(x, y);
                if over.is_some_and(|i| self.usable(i)) {
                    self.highlighted = over;
                    self.choose()
                } else {
                    EventResponse::HANDLED
                }
            }
            Event::MouseDown {
                button: MouseButton::Left,
                ..
            } => EventResponse::HANDLED,
            Event::KeyDown { vk, .. } => {
                let is = |key: u16| vk == u32::from(key);
                if is(VK_DOWN.0) {
                    let to = self.step(true, self.highlighted);
                    self.highlight(to)
                } else if is(VK_UP.0) {
                    let to = self.step(false, self.highlighted);
                    self.highlight(to)
                } else if is(VK_HOME.0) {
                    let to = (0..self.entries.len()).find(|&i| self.usable(i));
                    self.highlight(to)
                } else if is(VK_END.0) {
                    let to = (0..self.entries.len()).rev().find(|&i| self.usable(i));
                    self.highlight(to)
                } else if is(VK_RETURN.0) || is(VK_SPACE.0) {
                    self.choose()
                } else {
                    EventResponse::IGNORED
                }
            }
            Event::Char(c) if !c.is_control() && c != ' ' => self.letter(c),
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

#[cfg(test)]
mod tests;
