//! Pop-ups: one see-through window for context menus, drop-downs, the calendar and tooltips. It never takes the
//! activation, so opening one does not close the panel; it holds the mouse instead, and a click outside only closes it
//! (as a WPF menu does). It runs on the normal message loop: the owner is told with [`WM_POPUP`] and reads
//! [`Popups::events`]. Keys are the owner's to pass on, and so is closing when the owner loses the activation.

mod calendar;
mod menu;
mod place;
mod tip;

use std::cell::RefCell;
use std::rc::Rc;

use ti_win::PixelRect;
use ti_win::monitors::monitor_for_rect;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, WM_APP, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};
use windows::core::Result;

use crate::access::{Action, Tree};
use crate::graphics::{Canvas, Rect};
use crate::theme::Theme;
use crate::widget::{ActionId, Constraints, Event, Widget, WidgetHost, WidgetId};
use crate::window::{
    LayeredWindow, Modifiers, MouseButton, WindowContext, WindowHandler, WindowOptions,
};

pub use calendar::{Calendar, Date, month_grid};
pub use menu::{MenuEntry, MenuList};
pub use place::{Side, place};
pub use tip::TipText;

/// Posted to the owner (with the pop-up's number) when there is something to read.
pub const WM_POPUP: u32 = WM_APP + 0x210;
const CLASS: &str = "TaskIsland.Popup";
/// A tooltip sits this far under the pointer.
const CURSOR: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Closes on a choice.
    Menu,
    /// Stays until it is closed or a click lands outside.
    Panel,
    /// Takes neither the mouse nor the keys.
    Tooltip,
}

/// The card behind the content: corner radius and `Padding`; the 1 px border is extra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub radius: f32,
    pub pad: (f32, f32),
}

impl Surface {
    pub const MENU: Self = Self {
        radius: 10.0,
        pad: (4.0, 4.0),
    };
    /// The calendar's pop-up.
    pub const CARD: Self = Self {
        radius: 14.0,
        pad: (12.0, 12.0),
    };
    /// The list drop-down.
    pub const LIST: Self = Self {
        radius: 12.0,
        pad: (6.0, 6.0),
    };
    pub const TIP: Self = Self {
        radius: 6.0,
        pad: (8.0, 4.0),
    };

    /// Where the content starts.
    pub fn inset(self) -> (f32, f32) {
        (self.pad.0 + 1.0, self.pad.1 + 1.0)
    }
}

pub struct Spec {
    pub content: Box<dyn Widget>,
    /// In screen pixels.
    pub anchor: PixelRect,
    pub side: Side,
    pub surface: Surface,
    pub kind: Kind,
    /// The width of the whole pop-up, when the anchor decides it.
    pub width: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupEvent {
    Clicked(ActionId),
    /// A click outside, Escape or another window taking the mouse.
    Closed,
}

/// What pop-ups have reported, each with the number of the pop-up it came from.
#[derive(Default)]
struct Inbox {
    number: u32,
    queue: Vec<(u32, PopupEvent)>,
}

impl Inbox {
    /// The events of the pop-up open now; those of earlier ones are dropped.
    fn take(&mut self) -> Vec<PopupEvent> {
        let number = self.number;
        std::mem::take(&mut self.queue)
            .into_iter()
            .filter_map(|(n, event)| (n == number).then_some(event))
            .collect()
    }
}

type Shared = Rc<RefCell<Inbox>>;

struct View {
    host: WidgetHost,
    theme: Theme,
    surface: Surface,
    kind: Kind,
    name: &'static str,
    number: u32,
    inbox: Shared,
    owner: HWND,
    dpi: u32,
}

impl View {
    fn report(&mut self, event: PopupEvent) {
        self.inbox.borrow_mut().queue.push((self.number, event));
        // SAFETY: posting never re-enters a window procedure; a gone owner just fails.
        let _ = unsafe {
            PostMessageW(
                Some(self.owner),
                WM_POPUP,
                WPARAM(self.number as usize),
                LPARAM(0),
            )
        };
    }

    fn send(&mut self, ctx: &WindowContext, event: Event) {
        if self.host.handle_event(event, Some(ctx), &self.theme) {
            ctx.invalidate();
        }
        for clicked in self.host.take_clicked() {
            self.report(PopupEvent::Clicked(clicked.0));
        }
    }

    fn inside(ctx: &WindowContext, x: f32, y: f32) -> bool {
        let (w, h) = ctx.size_dips();
        x >= 0.0 && y >= 0.0 && x < w && y < h
    }

    fn button(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32, down: bool) {
        if down && !Self::inside(ctx, x, y) {
            self.report(PopupEvent::Closed);
            return;
        }
        let modifiers = Modifiers::current();
        let event = if down {
            Event::MouseDown {
                button,
                x,
                y,
                modifiers,
            }
        } else {
            Event::MouseUp {
                button,
                x,
                y,
                modifiers,
            }
        };
        self.send(ctx, event);
        // A scrollbar drag lets the mouse go when it ends: take it back.
        if !down {
            ctx.set_capture();
        }
    }
}

impl WindowHandler for View {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        let (w, h) = canvas.size_dips();
        let card = Rect::from_xywh(0.0, 0.0, w, h);
        canvas.fill_rounded_rect(card, self.surface.radius, self.theme.surface);
        let edge = Rect::new(0.5, 0.5, w - 0.5, h - 0.5);
        canvas.draw_rounded_rect(edge, self.surface.radius - 0.5, self.theme.stroke, 1.0);
        self.host.paint(canvas, &self.theme);
    }

    fn accessibility(&mut self) -> Option<Tree> {
        let mut nodes = Vec::new();
        self.host.root().access(&mut nodes);
        Some(Tree {
            name: self.name.to_owned(),
            nodes,
            scale: self.dpi as f32 / 96.0,
        })
    }

    fn access_action(
        &mut self,
        ctx: &WindowContext,
        id: WidgetId,
        action: Action,
        value: Option<String>,
    ) {
        if self
            .host
            .access_action(id, action, value.as_deref(), Some(ctx), &self.theme)
        {
            ctx.invalidate();
        }
        for clicked in self.host.take_clicked() {
            self.report(PopupEvent::Clicked(clicked.0));
        }
    }

    fn mouse_move(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        if Self::inside(ctx, x, y) {
            // With the mouse held Windows sends no cursor message.
            ctx.set_cursor(self.host.cursor_at(x, y));
            self.send(ctx, Event::MouseMove { x, y });
        } else {
            self.send(ctx, Event::MouseLeave);
        }
    }

    fn mouse_down(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        self.button(ctx, button, x, y, true);
    }

    fn mouse_up(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        self.button(ctx, button, x, y, false);
    }

    fn mouse_double_click(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        self.button(ctx, button, x, y, true);
    }

    fn mouse_wheel(&mut self, ctx: &WindowContext, delta: i32, x: f32, y: f32) {
        self.send(ctx, Event::MouseWheel { delta, x, y });
    }

    fn capture_changed(&mut self, _ctx: &WindowContext) {
        if self.kind != Kind::Tooltip {
            self.report(PopupEvent::Closed);
        }
    }
}

/// The pop-ups of one window: at most one menu or panel, and a tooltip.
pub struct Popups {
    owner: HWND,
    inbox: Shared,
    open: Option<(LayeredWindow, Kind)>,
    /// The open one has finished and is hidden; only its content is still read.
    done: bool,
    tip: Option<(LayeredWindow, String)>,
}

impl Popups {
    pub fn new(owner: HWND) -> Self {
        Self {
            owner,
            inbox: Shared::default(),
            open: None,
            done: false,
            tip: None,
        }
    }

    fn create(&self, spec: Spec, theme: &Theme, number: u32) -> Result<LayeredWindow> {
        let Spec {
            content,
            anchor,
            side,
            surface,
            kind,
            width,
        } = spec;
        let (_, work, scale) = monitor_for_rect(anchor);
        let (ix, iy) = surface.inset();
        let mut host = WidgetHost::new(content);
        let max_width = width.map_or(f32::INFINITY, |w| (w - ix * 2.0).max(0.0));
        let constraints = Constraints {
            min_width: if width.is_some() { max_width } else { 0.0 },
            max_width,
            ..Constraints::UNBOUNDED
        };
        let size = host.measure(constraints);
        host.layout(Rect::from_xywh(ix, iy, size.width, size.height));
        let (w, h) = (size.width + ix * 2.0, size.height + iy * 2.0);
        let pixels = |v: f32| (f64::from(v) * scale).ceil() as i32;
        let (x, y) = place(anchor, (pixels(w), pixels(h)), work, side);
        if kind == Kind::Menu {
            // The keys go to the list; nothing is highlighted yet.
            host.cycle_focus(false, None, theme);
        }
        let view = View {
            host,
            theme: *theme,
            surface,
            kind,
            name: if kind == Kind::Menu { "Menu" } else { "Pop-up" },
            number,
            inbox: self.inbox.clone(),
            owner: self.owner,
            dpi: (scale * 96.0).round() as u32,
        };
        let mut ex_style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if kind == Kind::Tooltip {
            ex_style |= WS_EX_TRANSPARENT;
        }
        let options = WindowOptions {
            title: "TaskIsland pop-up",
            x,
            y,
            width_dips: w,
            height_dips: h,
            style: WS_POPUP,
            ex_style,
            owner: Some(self.owner),
            message_filter: None,
            // A class name serves one window at a time; the tooltip takes a numbered one.
            class: (kind != Kind::Tooltip).then_some(CLASS),
        };
        LayeredWindow::new(options, view)
    }

    /// Opens a menu or panel, closing the one before; returns its number.
    pub fn open(&mut self, spec: Spec, theme: &Theme) -> Result<u32> {
        self.hide_tooltip();
        self.close();
        let number = self.inbox.borrow().number;
        let kind = spec.kind;
        let window = self.create(spec, theme, number)?;
        window.enable_access();
        window.show_no_activate();
        window.capture_mouse();
        self.open = Some((window, kind));
        self.done = false;
        Ok(number)
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some() && !self.done
    }

    /// Closes the menu or panel; whatever it still says is dropped.
    pub fn close(&mut self) {
        // The new number first: letting the mouse go reports once more.
        self.inbox.borrow_mut().number += 1;
        self.open = None;
    }

    /// Reads what happened since the last call, on [`WM_POPUP`].
    pub fn events(&mut self) -> Vec<PopupEvent> {
        let events = self.inbox.borrow_mut().take();
        let menu = self.open.as_ref().is_some_and(|(_, k)| *k == Kind::Menu);
        let done = events.iter().any(|e| match e {
            PopupEvent::Closed => true,
            PopupEvent::Clicked(_) => menu,
        });
        if done {
            self.done = true;
            // The window goes after its content was read by the owner, on the next close or open.
            if let Some((window, _)) = &self.open {
                window.hide();
                window.release_mouse();
            }
        }
        events
    }

    /// The open pop-up's content, to read a choice (the calendar's day).
    pub fn with_content<T: 'static, R>(&self, read: impl FnOnce(&T) -> R) -> Option<R> {
        let (window, _) = self.open.as_ref()?;
        window
            .with_handler::<View, _>(|view| view.host.root().as_any().downcast_ref().map(read))
            .flatten()
    }

    /// A key the owner got while the pop-up is open. True when it was used up here.
    pub fn key(&mut self, vk: u32) -> bool {
        if !self.is_open() {
            return false;
        }
        let Some((window, kind)) = &self.open else {
            return false;
        };
        if *kind == Kind::Tooltip {
            return false;
        }
        window.with_handler_ctx::<View, _>(|view, ctx| {
            if vk == u32::from(VK_ESCAPE.0) {
                view.report(PopupEvent::Closed);
            } else {
                let modifiers = Modifiers::current();
                view.send(ctx, Event::KeyDown { vk, modifiers });
            }
        });
        true
    }

    /// A typed character, for the letters of a menu.
    pub fn char(&mut self, c: char) -> bool {
        if !self.is_open() {
            return false;
        }
        let Some((window, _)) = &self.open else {
            return false;
        };
        window.with_handler_ctx::<View, _>(|view, ctx| view.send(ctx, Event::Char(c)));
        true
    }

    /// Shows `text` under the pointer at `(x, y)` in screen pixels, unless it shows already.
    pub fn tooltip(&mut self, text: &str, x: i32, y: i32, theme: &Theme) -> Result<()> {
        if self.is_open() || self.tip.as_ref().is_some_and(|(_, t)| t == text) {
            return Ok(());
        }
        self.tip = None;
        let spec = Spec {
            content: Box::new(TipText::new(text)),
            anchor: PixelRect::new(x, y, 0, 0),
            side: Side::Tooltip { cursor: CURSOR },
            surface: Surface::TIP,
            kind: Kind::Tooltip,
            width: None,
        };
        let window = self.create(spec, theme, 0)?;
        window.show_no_activate();
        self.tip = Some((window, text.to_owned()));
        Ok(())
    }

    pub fn hide_tooltip(&mut self) {
        self.tip = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real windows: opening takes neither the foreground nor the focus, and each pop-up has its own number.
    #[test]
    fn a_real_pop_up_leaves_the_foreground_alone() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, GetFocus};
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindowVisible};

        let owner = crate::window::LayeredWindow::new(
            WindowOptions::new("pop-up test owner", 0, 0, 10.0, 10.0),
            NoOwner,
        )
        .expect("an owner window");
        let spec = || Spec {
            content: Box::new(MenuList::new([Some(MenuEntry::new(ActionId(1), "Edit"))])),
            anchor: PixelRect::new(40, 40, 0, 0),
            side: Side::Point,
            surface: Surface::MENU,
            kind: Kind::Menu,
            width: None,
        };
        let theme = Theme::dark();
        let mut popups = Popups::new(owner.hwnd());
        // SAFETY: reads only.
        let before = unsafe { (GetForegroundWindow(), GetFocus()) };
        let first = popups.open(spec(), &theme).expect("a menu");
        let hwnd = popups.open.as_ref().expect("open").0.hwnd();
        // SAFETY: the window is live and of this thread.
        unsafe {
            assert!(IsWindowVisible(hwnd).as_bool());
            assert_eq!((GetForegroundWindow(), GetFocus()), before);
            assert_eq!(GetCapture(), hwnd);
        }
        assert!(popups.key(0x28), "the menu takes the arrow");
        assert!(popups.key(0x0D));
        assert_eq!(popups.events(), [PopupEvent::Clicked(ActionId(1))]);
        // SAFETY: as above; a choice hides a menu.
        unsafe {
            assert!(!IsWindowVisible(hwnd).as_bool());
            assert_ne!(GetCapture(), hwnd);
        }
        popups
            .tooltip("Delete task", 40, 40, &theme)
            .expect("a tooltip");
        assert!(popups.tip.is_some(), "a used menu keeps no tooltip away");
        let second = popups.open(spec(), &theme).expect("another");
        assert!(popups.tip.is_none(), "a menu hides the tooltip");
        assert!(second > first);
        assert!(popups.key(u32::from(VK_ESCAPE.0)));
        popups.close();
        assert!(
            popups.events().is_empty(),
            "the closed one is not heard any more"
        );
        popups
            .tooltip("Delete task", 40, 40, &theme)
            .expect("a tooltip");
        // SAFETY: as above.
        assert_eq!(unsafe { GetForegroundWindow() }, before.0);
    }

    struct NoOwner;

    impl WindowHandler for NoOwner {
        fn paint(&mut self, _canvas: &mut Canvas<'_>) {}
    }

    #[test]
    fn events_of_an_earlier_pop_up_are_ignored() {
        let mut inbox = Inbox {
            number: 3,
            queue: vec![
                (2, PopupEvent::Closed),
                (3, PopupEvent::Clicked(ActionId(7))),
                (1, PopupEvent::Clicked(ActionId(8))),
            ],
        };
        assert_eq!(inbox.take(), [PopupEvent::Clicked(ActionId(7))]);
        assert!(inbox.take().is_empty());
    }
}
