//! The window under a dialog: one solid, rounded card holding a widget tree, centred on the owner's monitor.
//! Escape and closing call `on_close`; Enter calls `on_enter` when the focused widget did not use it.

use std::cell::Cell;

use ti_win::monitors;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, IsWindowEnabled, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, IsWindow, IsWindowVisible, MSG, PostQuitMessage,
    SetForegroundWindow, TranslateMessage, WM_CLOSE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::Result;

use crate::graphics::{Canvas, Rect};
use crate::theme::ThemeColors;
use crate::widget::{Widget, WidgetHost, WidgetId};
use crate::window::{
    CursorKind, LayeredWindow, MouseButton, WindowContext, WindowHandler, WindowOptions,
};

const CORNER_RADIUS: f32 = 16.0;

pub(crate) struct CardWindowOptions<'a> {
    pub title: &'a str,
    pub width_dips: f32,
    pub height_dips: f32,
    pub owner: Option<HWND>,
    pub on_close: Option<Box<dyn FnMut()>>,
    pub on_enter: Option<Box<dyn FnMut()>>,
}

impl<'a> CardWindowOptions<'a> {
    pub fn new(title: &'a str, width_dips: f32, height_dips: f32) -> Self {
        Self {
            title,
            width_dips,
            height_dips,
            owner: None,
            on_close: None,
            on_enter: None,
        }
    }
}

struct CardHandler {
    host: WidgetHost,
    is_light: bool,
    card: Rect,
    on_close: Option<Box<dyn FnMut()>>,
    on_enter: Option<Box<dyn FnMut()>>,
}

impl CardHandler {
    fn theme(&self) -> &'static ThemeColors {
        ThemeColors::for_light(self.is_light)
    }
}

impl WindowHandler for CardHandler {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        let theme = self.theme();
        canvas.fill_rounded_rect(self.card, CORNER_RADIUS, theme.chrome_card);
        self.host.paint(canvas, theme, self.is_light);
    }

    fn hit_test(&self, x: f32, y: f32) -> bool {
        self.card.contains(x, y)
    }

    fn cursor_at(&self, x: f32, y: f32) -> CursorKind {
        self.host.cursor_at(x, y)
    }

    fn mouse_move(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        let (theme, is_light) = (self.theme(), self.is_light);
        self.host.on_mouse_move(ctx, x, y, theme, is_light);
    }

    fn mouse_leave(&mut self, ctx: &WindowContext) {
        let (theme, is_light) = (self.theme(), self.is_light);
        self.host.on_mouse_leave(ctx, theme, is_light);
    }

    fn mouse_down(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        let (theme, is_light) = (self.theme(), self.is_light);
        self.host.on_mouse_down(ctx, button, x, y, theme, is_light);
    }

    fn mouse_double_click(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        let theme = self.theme();
        let is_light = self.is_light;
        self.host
            .on_mouse_double_click(ctx, button, x, y, theme, is_light);
    }

    fn mouse_up(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        let (theme, is_light) = (self.theme(), self.is_light);
        self.host.on_mouse_up(ctx, button, x, y, theme, is_light);
    }

    fn mouse_wheel(&mut self, ctx: &WindowContext, delta: i32, x: f32, y: f32) {
        let theme = self.theme();
        let is_light = self.is_light;
        self.host.on_mouse_wheel(ctx, delta, x, y, theme, is_light);
    }

    fn raw_message(
        &mut self,
        _ctx: &WindowContext,
        msg: u32,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Option<LRESULT> {
        if msg == WM_CLOSE {
            if let Some(cb) = self.on_close.as_mut() {
                cb();
            }
            return Some(LRESULT(0));
        }
        None
    }

    fn key_down(&mut self, ctx: &WindowContext, vk: u32) {
        if vk == VK_ESCAPE.0 as u32 {
            if let Some(cb) = self.on_close.as_mut() {
                cb();
            }
            return;
        }
        let theme = self.theme();
        let is_light = self.is_light;
        let handled = self.host.on_key_down_handled(ctx, vk, theme, is_light);
        if !handled
            && vk == VK_RETURN.0 as u32
            && let Some(cb) = self.on_enter.as_mut()
        {
            cb();
        }
    }

    fn key_up(&mut self, ctx: &WindowContext, vk: u32) {
        let theme = self.theme();
        let is_light = self.is_light;
        self.host.on_key_up(ctx, vk, theme, is_light);
    }

    fn char_input(&mut self, ctx: &WindowContext, ch: char) {
        let theme = self.theme();
        let is_light = self.is_light;
        self.host.on_char(ctx, ch, theme, is_light);
    }

    fn focus_changed(&mut self, ctx: &WindowContext, focused: bool) {
        let theme = self.theme();
        let is_light = self.is_light;
        if self
            .host
            .set_window_focused(focused, Some(ctx), theme, is_light)
        {
            ctx.invalidate();
        }
    }

    fn timer(&mut self, ctx: &WindowContext, id: usize) {
        let theme = self.theme();
        let is_light = self.is_light;
        self.host.on_timer(ctx, id, theme, is_light);
    }
}

pub(crate) struct CardWindow {
    window: LayeredWindow,
}

impl CardWindow {
    pub fn new(
        options: CardWindowOptions<'_>,
        is_light: bool,
        root: Box<dyn Widget>,
    ) -> Result<Self> {
        let (work_area, _, scale) = monitors::monitor_for_window_or_cursor(options.owner);
        let centre = |start: i32, room: i32, size: f32| {
            start
                + ((f64::from(room) - f64::from(size) * scale) / 2.0)
                    .round()
                    .max(0.0) as i32
        };
        let x = centre(work_area.left, work_area.width, options.width_dips);
        let y = centre(work_area.top, work_area.height, options.height_dips);

        let card = Rect::from_xywh(0.0, 0.0, options.width_dips, options.height_dips);
        let mut host = WidgetHost::new(root);
        host.layout(card);
        let handler = CardHandler {
            host,
            is_light,
            card,
            on_close: options.on_close,
            on_enter: options.on_enter,
        };

        let mut win =
            WindowOptions::new(options.title, x, y, options.width_dips, options.height_dips);
        win.style = WS_POPUP;
        win.ex_style = WS_EX_TOOLWINDOW;
        win.owner = options.owner;
        Ok(Self {
            window: LayeredWindow::new(win, handler)?,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    pub fn focus_widget(&self, target: WidgetId) {
        let _ = self.window.with_handler_ctx::<CardHandler, _>(|h, ctx| {
            let (theme, is_light) = (h.theme(), h.is_light);
            h.host.set_focus(Some(target), Some(ctx), theme, is_light);
        });
        self.window.invalidate();
    }

    /// Shows the window modally over an optional visible `owner` and pumps
    /// Win32 messages until `done.get()` becomes `true`.
    pub fn run_modal(&self, owner: Option<HWND>, done: &Cell<bool>) {
        struct OwnerGuard(Option<HWND>);
        impl Drop for OwnerGuard {
            fn drop(&mut self) {
                if let Some(hwnd) = self.0 {
                    // SAFETY: re-enables the owner window we disabled on entry.
                    if unsafe { IsWindow(Some(hwnd)).as_bool() } {
                        // SAFETY: `hwnd` is still a valid window.
                        let _ = unsafe { EnableWindow(hwnd, true) };
                        // SAFETY: restores focus back to the owner window.
                        let _ = unsafe { SetForegroundWindow(hwnd) };
                    }
                }
            }
        }

        let disabled_owner = owner.filter(|&hwnd| {
            hwnd != self.hwnd()
                // SAFETY: read-only window state queries on a candidate owner HWND.
                && unsafe { IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool() && IsWindowEnabled(hwnd).as_bool() }
        });
        if let Some(hwnd) = disabled_owner {
            // SAFETY: disables the visible owner window for true modal focus.
            let _ = unsafe { EnableWindow(hwnd, false) };
        }
        let _owner_guard = OwnerGuard(disabled_owner);

        self.window.show();
        // SAFETY: brings our modal dialog to the foreground.
        let _ = unsafe { SetForegroundWindow(self.hwnd()) };

        let mut msg = MSG::default();
        while !done.get() {
            // SAFETY: standard Win32 message loop for the current UI thread.
            let status = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            if status.0 <= 0 {
                if status.0 == 0 {
                    // SAFETY: reposts WM_QUIT so the outer app loop exits cleanly.
                    unsafe { PostQuitMessage(msg.wParam.0 as i32) };
                }
                break;
            }
            // SAFETY: translates virtual-key messages and dispatches to WndProc.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        self.window.hide();
    }
}
