//! `TextBox` with the `QuickAddBox` and `FieldBox` styles (and, as an area, the notes box): caret and selection by mouse and keys, undo and redo,
//! clipboard, length limit. The editing rules are in [`super::edit`]; an input method (IME) shows its unfinished text
//! in Windows' own composition window at the caret, and keeps Enter to itself until it is done.

use std::any::Any;
use std::cell::Cell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_BACK, VK_C, VK_DELETE, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP,
    VK_V, VK_X, VK_Y, VK_Z,
};

use super::edit::{Editor, Source};
use crate::access::{AccessNode, Role};
use crate::graphics::{Color, Rect, Transform2D};
use crate::popup::{MenuEntry, MenuList};
use crate::text::{TextLayout, TextStyle, measure_text};
use crate::widget::{
    ActionId, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};
use crate::window::{CursorKind, Modifiers, MouseButton, WindowContext};

const CARET_BLINK_TIMER_ID: usize = 0x4746_0101;
const CARET_BLINK_MS: u32 = 530;
const CARET_WIDTH: f32 = 1.0;
/// `MinHeight` and `MaxHeight` of the notes box.
const AREA_HEIGHT: (f32, f32) = (52.0, 96.0);

/// The clipboard, so that tests never touch the real one.
pub trait Clipboard {
    fn get_text(&mut self, owner: Option<HWND>) -> Option<String>;
    fn set_text(&mut self, owner: Option<HWND>, text: &str) -> bool;
}

#[derive(Default)]
pub struct SystemClipboard;

impl Clipboard for SystemClipboard {
    fn get_text(&mut self, owner: Option<HWND>) -> Option<String> {
        ti_win::clipboard::get_text(owner)
    }

    fn set_text(&mut self, owner: Option<HWND>, text: &str) -> bool {
        ti_win::clipboard::set_text(owner, text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxStyle {
    /// No border or background of its own, 14 px (the add and search rows draw around it).
    QuickAdd,
    /// A raised field with an accent border while it has the focus, 13 px.
    Field,
}

impl BoxStyle {
    fn font_size(self) -> f32 {
        match self {
            Self::QuickAdd => 14.0,
            Self::Field => 13.0,
        }
    }

    /// Left/right and top/bottom space around the text (`Padding` plus the 1 px border).
    fn inset(self) -> (f32, f32) {
        match self {
            Self::QuickAdd => (0.0, 0.0),
            Self::Field => (11.0, 7.0),
        }
    }
}

/// An entry of the right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditCommand {
    Cut,
    Copy,
    Paste,
}

/// A key the owner takes before the box does (`PreviewKeyDown`).
struct HandedOver {
    vk: u32,
    ctrl: bool,
    action: ActionId,
}

pub struct TextBox {
    id: WidgetId,
    style: BoxStyle,
    name: String,
    hint: String,
    editor: Editor,
    clipboard: Box<dyn Clipboard>,
    changed: Option<ActionId>,
    menu: Option<ActionId>,
    keys: Vec<HandedOver>,
    size: (Option<f32>, Option<f32>),
    font: Option<f32>,
    scroll_x: Cell<f32>,
    scroll_y: Cell<f32>,
    /// Where Up and Down aim, kept while they are pressed one after the other.
    column: Option<f32>,
    caret_on: bool,
    dragging: bool,
    enabled: bool,
    bounds: Rect,
}

impl TextBox {
    pub fn new(style: BoxStyle, name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: WidgetId::next(),
            style,
            name: name.into(),
            hint: String::new(),
            editor: Editor::new(text),
            clipboard: Box::new(SystemClipboard),
            changed: None,
            menu: None,
            keys: Vec::new(),
            size: (None, None),
            font: None,
            scroll_x: Cell::new(0.0),
            scroll_y: Cell::new(0.0),
            column: None,
            caret_on: true,
            dragging: false,
            enabled: true,
            bounds: Rect::default(),
        }
    }

    /// Wrapping, several lines (`AcceptsReturn`): grows from 52 to 96, then scrolls.
    pub fn area(mut self) -> Self {
        self.editor.set_multiline();
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// `MaxLength`, in UTF-16 units.
    pub fn max_units(mut self, max: usize) -> Self {
        self.editor.set_limit(max);
        self
    }

    pub fn clipboard(mut self, clipboard: Box<dyn Clipboard>) -> Self {
        self.clipboard = clipboard;
        self
    }

    /// Reported each time the user changes the text.
    pub fn on_change(mut self, action: ActionId) -> Self {
        self.changed = Some(action);
        self
    }

    /// Reported on a right click; the owner shows the menu and calls [`TextBox::command`].
    pub fn on_menu(mut self, action: ActionId) -> Self {
        self.menu = Some(action);
        self
    }

    /// The owner takes this key (with or without Ctrl) before the box does.
    pub fn on_preview_key(mut self, vk: u16, ctrl: bool, action: ActionId) -> Self {
        self.keys.push(HandedOver {
            vk: u32::from(vk),
            ctrl,
            action,
        });
        self
    }

    pub fn size(mut self, width: Option<f32>, height: Option<f32>) -> Self {
        self.size = (width, height);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font = Some(size);
        self
    }

    pub fn enabled_if(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    pub fn text(&self) -> &str {
        self.editor.text()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.editor.set_text(text);
        self.scroll_x.set(0.0);
        self.scroll_y.set(0.0);
        self.column = None;
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn select_all(&mut self) {
        self.editor.select_all();
    }

    /// Whether the menu entry is grey.
    pub fn can(&mut self, command: EditCommand, owner: Option<HWND>) -> bool {
        let selected = !self.editor.selected().is_empty();
        match command {
            EditCommand::Cut | EditCommand::Copy => selected,
            EditCommand::Paste => self
                .clipboard
                .get_text(owner)
                .is_some_and(|t| !t.is_empty()),
        }
    }

    /// Runs a menu entry. True when the text changed.
    pub fn command(&mut self, command: EditCommand, owner: Option<HWND>) -> bool {
        match command {
            EditCommand::Copy | EditCommand::Cut => {
                let selected = self.editor.selected().to_owned();
                if selected.is_empty() || !self.clipboard.set_text(owner, &selected) {
                    return false;
                }
                command == EditCommand::Cut && self.editor.delete_selection()
            }
            EditCommand::Paste => self
                .clipboard
                .get_text(owner)
                .is_some_and(|text| self.editor.insert(&text, Source::Other)),
        }
    }

    /// The right-click menu (`ContextMenu` of a WPF text box); each action is reported for its command.
    pub fn menu(&mut self, owner: Option<HWND>, actions: [ActionId; 3]) -> MenuList {
        let entries = [
            (EditCommand::Cut, "Cut"),
            (EditCommand::Copy, "Copy"),
            (EditCommand::Paste, "Paste"),
        ];
        MenuList::new(
            entries
                .into_iter()
                .zip(actions)
                .map(|((command, label), action)| {
                    Some(MenuEntry::new(action, label).enabled_if(self.can(command, owner)))
                }),
        )
    }

    fn style(&self, color: Color) -> TextStyle {
        let area = self.editor.multiline();
        TextStyle::body(self.font.unwrap_or(self.style.font_size()), color)
            .with_ellipsis(false)
            .with_wrap(area)
            .with_vertical_center(!area)
    }

    fn text_rect(&self) -> Rect {
        let (x, y) = self.style.inset();
        let y = if self.editor.multiline() { y } else { 0.0 };
        let b = self.bounds;
        Rect::new(
            b.left + x,
            b.top + y,
            (b.right - x).max(b.left + x + 1.0),
            (b.bottom - y).max(b.top + y + 1.0),
        )
    }

    fn layout(&self) -> Option<TextLayout> {
        let inner = self.text_rect();
        let (width, height) = if self.editor.multiline() {
            (inner.width(), 100_000.0)
        } else {
            (100_000.0, inner.height())
        };
        TextLayout::new(self.editor.text(), width, height, &self.style(Color::WHITE)).ok()
    }

    /// Scrolls so the caret shows, without leaving a gap after the text; tells the input method where the caret is.
    fn follow_caret(&self, window: Option<&WindowContext>) {
        let Some(layout) = self.layout() else {
            return;
        };
        let inner = self.text_rect();
        let caret = layout.caret_rect(self.editor.caret());
        if self.editor.multiline() {
            let content = layout.measure().height;
            let y = self
                .scroll_y
                .get()
                .min((content - inner.height()).max(0.0))
                .max(caret.y + caret.height - inner.height())
                .min(caret.y)
                .max(0.0);
            self.scroll_y.set(y);
        } else {
            let room = inner.width() - CARET_WIDTH - 1.0;
            let end = layout.caret_rect(self.editor.text().len()).x;
            let x = self
                .scroll_x
                .get()
                .min((end - room).max(0.0))
                .max(caret.x - room)
                .min(caret.x)
                .max(0.0);
            self.scroll_x.set(x);
        }
        if let Some(window) = window {
            window.set_ime_caret_pos(
                inner.left + caret.x - self.scroll_x.get(),
                inner.top + caret.y + caret.height - self.scroll_y.get(),
            );
        }
    }

    pub fn scroll(&self) -> f32 {
        if self.editor.multiline() {
            self.scroll_y.get()
        } else {
            self.scroll_x.get()
        }
    }

    fn position_at(&self, x: f32, y: f32) -> usize {
        let inner = self.text_rect();
        let y = if self.editor.multiline() {
            y - inner.top + self.scroll_y.get()
        } else {
            inner.height() / 2.0
        };
        self.layout().map_or(0, |layout| {
            layout
                .hit_test_point(x - inner.left + self.scroll_x.get(), y)
                .byte_index
        })
    }

    /// Up or Down by one visible line, aiming at the same column.
    fn line_step(&mut self, down: bool, extend: bool) {
        let Some(layout) = self.layout() else {
            return;
        };
        let caret = layout.caret_rect(self.editor.caret());
        let column = *self.column.get_or_insert(caret.x);
        let y = if down {
            caret.y + caret.height * 1.5
        } else {
            caret.y - caret.height * 0.5
        };
        if y < 0.0 || y > layout.measure().height {
            return;
        }
        let at = layout.hit_test_point(column, y).byte_index;
        self.editor.move_to(at, extend);
    }

    /// Home and End go to the ends of the line one sees.
    fn line_end(&mut self, end: bool, extend: bool) {
        if !self.editor.multiline() {
            let at = if end { self.editor.text().len() } else { 0 };
            self.editor.move_to(at, extend);
            return;
        }
        let Some(layout) = self.layout() else {
            return;
        };
        let caret = layout.caret_rect(self.editor.caret());
        let x = if end { 100_000.0 } else { 0.0 };
        let at = layout
            .hit_test_point(x, caret.y + caret.height / 2.0)
            .byte_index;
        self.editor.move_to(at, extend);
        // The end of a wrapped line is also the start of the next one: stay on this line, before the space.
        if end && layout.caret_rect(self.editor.caret()).y > caret.y + 1.0 {
            self.editor.left(false, extend);
        }
    }

    /// After a key, click or edit: the caret shows at once and is in view.
    fn settle(&mut self, window: Option<&WindowContext>, changed: bool) -> EventResponse {
        self.caret_on = true;
        if let Some(window) = window {
            window.set_timer(CARET_BLINK_TIMER_ID, CARET_BLINK_MS);
        }
        self.follow_caret(window);
        let mut response = EventResponse::REPAINT;
        if changed {
            response.clicked = self.changed;
        }
        response
    }

    fn key(&mut self, vk: u32, m: Modifiers, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Some(taken) = self.keys.iter().find(|k| k.vk == vk && k.ctrl == m.ctrl) {
            let mut response = EventResponse::HANDLED;
            response.clicked = Some(taken.action);
            return response;
        }
        let owner = ctx.window.map(|w| w.hwnd());
        let area = self.editor.multiline();
        if area && !m.ctrl && (vk == u32::from(VK_UP.0) || vk == u32::from(VK_DOWN.0)) {
            self.line_step(vk == u32::from(VK_DOWN.0), m.shift);
            return self.settle(ctx.window, false);
        }
        // AltGr arrives as Ctrl+Alt and types a character, so it is no shortcut.
        let shortcut = m.ctrl && !m.alt;
        let is = |key: u16| vk == u32::from(key);
        let changed = if shortcut && is(VK_A.0) {
            self.editor.select_all();
            false
        } else if shortcut && is(VK_C.0) {
            self.command(EditCommand::Copy, owner)
        } else if shortcut && is(VK_X.0) {
            self.command(EditCommand::Cut, owner)
        } else if shortcut && is(VK_V.0) {
            self.command(EditCommand::Paste, owner)
        } else if shortcut && is(VK_Z.0) {
            self.editor.undo()
        } else if shortcut && is(VK_Y.0) {
            self.editor.redo()
        } else if is(VK_LEFT.0) {
            self.editor.left(m.ctrl, m.shift);
            false
        } else if is(VK_RIGHT.0) {
            self.editor.right(m.ctrl, m.shift);
            false
        } else if is(VK_HOME.0) || is(VK_END.0) {
            if m.ctrl {
                let at = if is(VK_END.0) {
                    self.editor.text().len()
                } else {
                    0
                };
                self.editor.move_to(at, m.shift);
            } else {
                self.line_end(is(VK_END.0), m.shift);
            }
            false
        } else if area && !m.ctrl && is(VK_RETURN.0) {
            self.editor.insert("\n", Source::Other)
        } else if is(VK_BACK.0) {
            self.editor.backspace(m.ctrl)
        } else if is(VK_DELETE.0) {
            self.editor.delete(m.ctrl)
        } else {
            return EventResponse::IGNORED;
        };
        self.column = None;
        self.settle(ctx.window, changed)
    }
}

impl Widget for TextBox {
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
        let width = self.size.0.unwrap_or(if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            200.0
        });
        let (x, y) = self.style.inset();
        let area = self.editor.multiline();
        let text = if area && !self.editor.text().is_empty() {
            self.editor.text()
        } else {
            "Ag"
        };
        let room = (width - x * 2.0).max(1.0);
        let style = self.style(Color::WHITE);
        let mut height = measure_text(text, room, 100_000.0, &style).height + y * 2.0;
        // A break at the very end has an empty line after it.
        if text.ends_with('\n') {
            height += measure_text("Ag", room, 100.0, &style).height;
        }
        if area {
            height = height.clamp(AREA_HEIGHT.0, AREA_HEIGHT.1);
        }
        constraints.constrain(Size::new(width, self.size.1.unwrap_or(height)))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn cursor(&self, _x: f32, _y: f32) -> CursorKind {
        if self.enabled {
            CursorKind::IBeam
        } else {
            CursorKind::Arrow
        }
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let mut node = AccessNode::new(self.id, Role::TextInput, self.name.as_str(), self.bounds);
        node.value = Some(self.editor.text().to_owned());
        node.help = self.hint.clone();
        node.enabled = self.enabled;
        out.push(node);
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let theme = ctx.theme;
        let focused = self.enabled && ctx.is_focused(self.id);
        let b = self.bounds;
        if self.style == BoxStyle::Field {
            ctx.canvas.fill_rounded_rect(b, 10.0, theme.surface_raised);
            if focused {
                let edge = Rect::new(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                ctx.canvas.draw_rounded_rect(edge, 9.5, theme.accent, 1.0);
            }
        }
        if !self.editor.multiline() {
            self.follow_caret(None);
        }
        let Some(layout) = self.layout() else {
            return;
        };
        let inner = self.text_rect();
        let (scroll_x, scroll_y) = (self.scroll_x.get(), self.scroll_y.get());
        let (lo, hi) = self.editor.selection();
        let selected = if focused && lo < hi {
            layout.selection_rects(lo, hi)
        } else {
            Vec::new()
        };
        if self.editor.text().is_empty() && !self.hint.is_empty() {
            let left = if self.style == BoxStyle::QuickAdd {
                2.0
            } else {
                0.0
            };
            let at = Rect::new(inner.left + left, inner.top, inner.right, inner.bottom);
            let style = self.style(theme.text_tertiary).with_ellipsis(true);
            ctx.canvas.draw_text(&self.hint, at, &style);
        }
        let caret = layout.caret_rect(self.editor.caret());
        let text_color = theme.text_primary;
        let accent = theme.accent;
        let show_caret = focused && self.caret_on;
        let clip = Rect::new(inner.left, inner.top, inner.right + 1.0, inner.bottom);
        ctx.canvas.with_clip_rect(clip, |canvas| {
            let shift = Transform2D::translate(inner.left - scroll_x, inner.top - scroll_y);
            canvas.with_transform(shift, |canvas| {
                for r in &selected {
                    canvas.fill_rect(*r, accent.with_alpha(0.4));
                }
                canvas.draw_text_layout(&layout, 0.0, 0.0, text_color, 0.0);
                if show_caret {
                    let at = Rect::from_xywh(caret.x, caret.y, CARET_WIDTH, caret.height);
                    canvas.fill_rect(at, accent);
                }
            });
        });
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if !self.enabled {
            return EventResponse::IGNORED;
        }
        match *event {
            Event::FocusGained => self.settle(ctx.window, false),
            Event::FocusLost => {
                self.dragging = false;
                if let Some(window) = ctx.window {
                    window.kill_timer(CARET_BLINK_TIMER_ID);
                }
                EventResponse::REPAINT
            }
            Event::Timer(CARET_BLINK_TIMER_ID) => {
                self.caret_on = !self.caret_on;
                EventResponse::REPAINT
            }
            Event::MouseDown {
                button: MouseButton::Left,
                x,
                y,
                modifiers,
                ..
            } => {
                let at = self.position_at(x, y);
                self.editor.move_to(at, modifiers.shift);
                self.column = None;
                self.dragging = true;
                self.settle(ctx.window, false)
                    .with_focus(self.id)
                    .with_capture(self.id)
            }
            Event::MouseDoubleClick {
                button: MouseButton::Left,
                x,
                y,
                ..
            } => {
                let at = self.position_at(x, y);
                self.editor.select_word(at);
                self.settle(ctx.window, false).with_focus(self.id)
            }
            Event::MouseDown {
                button: MouseButton::Right,
                x,
                y,
                ..
            } => {
                // A right click keeps a selection it lands in.
                let at = self.position_at(x, y);
                let (lo, hi) = self.editor.selection();
                if at < lo || at > hi {
                    self.editor.move_to(at, false);
                }
                let mut response = self.settle(ctx.window, false).with_focus(self.id);
                response.clicked = self.menu;
                response
            }
            Event::MouseMove { x, y } if self.dragging => {
                let at = self.position_at(x, y);
                self.editor.move_to(at, true);
                self.settle(ctx.window, false)
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
                EventResponse::REPAINT.with_release_capture()
            }
            Event::MouseWheel { delta, .. } if self.editor.multiline() => {
                let content = self.layout().map_or(0.0, |l| l.measure().height);
                let most = (content - self.text_rect().height()).max(0.0);
                if most == 0.0 {
                    return EventResponse::IGNORED;
                }
                let y = self.scroll_y.get() - delta as f32 / 120.0 * 48.0;
                self.scroll_y.set(y.clamp(0.0, most));
                EventResponse::REPAINT
            }
            Event::Char(c) if !c.is_control() => {
                self.column = None;
                let mut buffer = [0; 4];
                let changed = self
                    .editor
                    .insert(c.encode_utf8(&mut buffer), Source::Typing);
                self.settle(ctx.window, changed)
            }
            Event::KeyDown { vk, modifiers } => self.key(vk, modifiers, ctx),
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
