//! The Settings window (`Views/SettingsWindow.xaml`): a normal window with a title bar, built when it is opened and
//! dropped when it is closed. It talks to nobody: what the user does comes out as [`Act`]s, posted to the main window.

mod pages;
pub(crate) mod widgets;

use std::any::Any;
use std::cell::RefCell;

use ti_bridge::SettingsPage;
use ti_ui::access::{AccessNode, Action, Role, Tree};
use ti_ui::graphics::{Canvas, Rect};
use ti_ui::theme::Theme;
use ti_ui::widget::{
    Constraints, Event, EventCtx, EventResponse, FocusStop, PaintCtx, ScrollView, Size, Spacer,
    Widget, WidgetHost, WidgetId,
};
use ti_ui::window::WindowOptions;
use ti_ui::window::{CursorKind, FramedWindow, MouseButton, WindowContext, WindowHandler};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_CLOSE, WM_SYSCHAR, WM_SYSKEYDOWN, WS_OVERLAPPEDWINDOW,
};

pub use pages::PAGES;
pub use widgets::{Act, point};
use widgets::{Data, Shared};

pub const TITLE: &str = "TaskIsland Settings";
const SIZE: (f32, f32) = (640.0, 580.0);
const SMALLEST: (f32, f32) = (560.0, 460.0);
/// The navigation column, and its `Margin="10,16,6,12"`.
const NAV: f32 = 170.0;

/// What the window posts to the main one.
pub const WM_SETTINGS: u32 = 0x8000 + 0x230;
/// What [`WM_SETTINGS`] is about, in its `wparam`.
pub const NEWS_ACTS: usize = 1;
pub const NEWS_CLOSE: usize = 2;
pub const NEWS_POPUP: usize = 3;
pub const NEWS_KEY: usize = 4;
pub const NEWS_CHAR: usize = 5;
pub const NEWS_TIP: usize = 7;

/// The navigation on the left, the version under it, and the page that scrolls.
struct Frame {
    id: WidgetId,
    bounds: Rect,
    nav: Box<dyn Widget>,
    foot: Box<dyn Widget>,
    scroll: ScrollView,
}

impl Frame {
    fn new() -> Self {
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
            nav: Box::new(Spacer::new(0.0, 0.0)),
            foot: Box::new(Spacer::new(0.0, 0.0)),
            scroll: ScrollView::new(Box::new(Spacer::new(0.0, 0.0))),
        }
    }
}

impl Widget for Frame {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(constraints.max_width, constraints.max_height))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let side = |height: f32| Constraints {
            min_width: NAV - 16.0,
            min_height: 0.0,
            max_width: NAV - 16.0,
            max_height: height,
        };
        let (left, top, bottom) = (bounds.left + 10.0, bounds.top + 16.0, bounds.bottom - 12.0);
        let height = (bottom - top).max(0.0);
        let nav = self.nav.measure(side(height));
        self.nav
            .arrange(Rect::from_xywh(left, top, NAV - 16.0, nav.height));
        let foot = self.foot.measure(side(height));
        self.foot.arrange(Rect::from_xywh(
            left,
            bottom - foot.height,
            NAV - 16.0,
            foot.height,
        ));
        let page = Rect::new(bounds.left + NAV, bounds.top, bounds.right, bounds.bottom);
        self.scroll.measure(Constraints {
            min_width: page.width(),
            min_height: 0.0,
            max_width: page.width(),
            max_height: page.height(),
        });
        self.scroll.arrange(page);
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        self.nav.paint(ctx);
        self.foot.paint(ctx);
        self.scroll.paint(ctx);
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        self.nav.access(out);
        self.foot.access(out);
        self.scroll.access(out);
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.nav
            .hit_test(x, y)
            .or_else(|| self.scroll.hit_test(x, y))
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        if x < self.bounds.left + NAV {
            self.nav.cursor(x, y)
        } else {
            self.scroll.cursor(x, y)
        }
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.scroll.tooltip(x, y)
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        self.nav.collect_focusable(out);
        self.scroll.collect_focusable(out);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        let at = match *event {
            Event::MouseWheel { x, y, .. } => Some((x, y)),
            _ => point(event),
        };
        match at {
            Some((x, _)) if x < self.bounds.left + NAV => self.nav.on_event(event, ctx),
            Some(_) => self.scroll.on_event(event, ctx),
            None => EventResponse::IGNORED,
        }
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        if let Some(response) = self.nav.dispatch_to(target, event, ctx) {
            return Some(response);
        }
        self.scroll.dispatch_to(target, event, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

struct View {
    host: WidgetHost,
    data: Data,
    /// Nothing is drawn until the brain has sent the first one.
    page: Option<SettingsPage>,
    chosen: usize,
    theme: Theme,
    undo: Option<String>,
    main: HWND,
    size: (f32, f32),
    dpi: u32,
    popup_open: bool,
    /// The focus and tooltip the last look found.
    focused: Option<WidgetId>,
    tip: Option<String>,
    /// Show the Reminders section at the first chance (`--settings reminders`).
    reminders: bool,
}

impl View {
    fn frame(&mut self) -> &mut Frame {
        // `View::new` makes the host with a `Frame`, and nothing replaces it.
        self.host
            .root_mut()
            .as_any_mut()
            .downcast_mut()
            .expect("the settings frame")
    }

    fn post(&self, news: usize, value: isize) {
        let _ = ti_win::message_window::post_message(
            self.main,
            WM_SETTINGS,
            WPARAM(news),
            LPARAM(value),
        );
    }

    fn capturing(&self) -> bool {
        let hotkey = widgets::id_of(&self.data, "hotkey");
        self.host.focused() == Some(hotkey)
    }

    fn layout(&mut self) {
        let (width, height) = self.size;
        self.host.layout(Rect::from_xywh(0.0, 0.0, width, height));
    }

    /// Builds the page shown from the latest message, keeping where it was scrolled to.
    fn build(&mut self) {
        let Some(page) = self.page.take() else {
            return;
        };
        let view = pages::View {
            page: &page,
            data: &self.data,
            theme: &self.theme,
            undo: self.undo.as_deref(),
            capturing: self.capturing(),
        };
        let (nav, foot, content) = (view.nav(self.chosen), view.foot(), view.page(self.chosen));
        self.page = Some(page);
        let frame = self.frame();
        let at = frame.scroll.scroll_y();
        frame.nav = nav;
        frame.foot = foot;
        frame.scroll = ScrollView::new(content);
        self.layout();
        self.frame().scroll.set_scroll_y(at);
        self.layout();
        if std::mem::take(&mut self.reminders) {
            self.reveal(
                |node| node.role == Role::Label && node.name == "Reminders",
                true,
            );
        }
    }

    /// Scrolls until the node is in sight, at the top if asked.
    fn reveal(&mut self, wanted: impl Fn(&AccessNode) -> bool, to_top: bool) {
        let mut nodes = Vec::new();
        self.frame().scroll.access(&mut nodes);
        let Some(node) = nodes.iter().find(|n| wanted(n)) else {
            return;
        };
        let height = self.size.1;
        let at = self.frame().scroll.scroll_y();
        let by = if to_top || node.bounds.top < 0.0 {
            node.bounds.top - 8.0
        } else if node.bounds.bottom > height {
            node.bounds.bottom - height + 8.0
        } else {
            return;
        };
        self.frame().scroll.set_scroll_y(at + by);
        self.layout();
    }

    /// What follows every input: the acts go out, a moved focus is brought into sight, the tooltip is kept up.
    fn after(&mut self, ctx: &WindowContext, repaint: bool) {
        let focused = self.host.focused();
        let mut repaint = repaint;
        if focused != self.focused {
            let hotkey = widgets::id_of(&self.data, "hotkey");
            let was = std::mem::replace(&mut self.focused, focused);
            if self.host.keyboard()
                && let Some(id) = focused
            {
                self.reveal(|node| node.id == id, false);
            }
            // The hint under the shortcut box comes and goes with the keyboard.
            if was == Some(hotkey) || focused == Some(hotkey) {
                self.build();
            }
            repaint = true;
        }
        let tip = if self.host.tooltip_visible() {
            self.host.tooltip_text().map(str::to_owned)
        } else {
            None
        };
        if tip != self.tip {
            self.tip = tip;
            self.post(NEWS_TIP, 0);
        }
        if !self.data.borrow().acts.is_empty() {
            self.post(NEWS_ACTS, 0);
        }
        if repaint {
            ctx.invalidate();
        }
    }

    fn send(&mut self, ctx: &WindowContext, event: Event) {
        let repaint = self.host.handle_event(event, Some(ctx), &self.theme);
        self.after(ctx, repaint);
    }

    fn button(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32, down: bool) {
        let modifiers = ctx.modifiers();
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
    }

    fn key(&mut self, ctx: &WindowContext, vk: u32) {
        if self.popup_open {
            self.post(NEWS_KEY, vk as isize);
            return;
        }
        let modifiers = ctx.modifiers();
        self.send(ctx, Event::KeyDown { vk, modifiers });
    }
}

impl WindowHandler for View {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        let (width, height) = canvas.size_dips();
        self.size = (width, height);
        // The C# window falls back to this solid colour where Windows has no Mica.
        canvas.fill_rect(Rect::from_xywh(0.0, 0.0, width, height), self.theme.surface);
        self.layout();
        self.host.paint(canvas, &self.theme);
    }

    fn min_size(&self) -> Option<(f32, f32)> {
        Some(SMALLEST)
    }

    fn size_changed(&mut self, ctx: &WindowContext, width: f32, height: f32) {
        self.size = (width, height);
        self.dpi = ctx.dpi();
        self.layout();
        ctx.invalidate();
    }

    fn dpi_changed(&mut self, ctx: &WindowContext, dpi: u32) {
        self.dpi = dpi;
        ctx.invalidate();
    }

    fn mouse_move(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        self.send(ctx, Event::MouseMove { x, y });
    }

    fn mouse_leave(&mut self, ctx: &WindowContext) {
        self.send(ctx, Event::MouseLeave);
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
        let mut data = self.data.borrow_mut();
        data.dragging = None;
    }

    fn key_down(&mut self, ctx: &WindowContext, vk: u32) {
        self.key(ctx, vk);
    }

    fn char_input(&mut self, ctx: &WindowContext, ch: char) {
        if self.popup_open {
            self.post(NEWS_CHAR, ch as isize);
            return;
        }
        self.send(ctx, Event::Char(ch));
    }

    fn timer(&mut self, ctx: &WindowContext, id: usize) {
        self.send(ctx, Event::Timer(id));
    }

    fn cursor_at(&self, x: f32, y: f32) -> CursorKind {
        self.host.cursor_at(x, y)
    }

    fn raw_message(
        &mut self,
        ctx: &WindowContext,
        msg: u32,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Option<LRESULT> {
        match msg {
            WM_CLOSE => self.post(NEWS_CLOSE, 0),
            // With Alt held, keys arrive this way: the shortcut box wants them.
            WM_SYSKEYDOWN if self.capturing() => self.key(ctx, wparam.0 as u32),
            WM_SYSCHAR if self.capturing() => {}
            ti_ui::popup::WM_POPUP => self.post(NEWS_POPUP, 0),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn accessibility(&mut self) -> Option<Tree> {
        let mut nodes = Vec::new();
        self.host.root().access(&mut nodes);
        if let Some(focused) = self.host.focused()
            && let Some(node) = nodes.iter_mut().find(|n| n.id == focused)
        {
            node.focused = true;
        }
        Some(Tree {
            name: TITLE.to_owned(),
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
        // A slider is told its number; everything else is pressed the way a user would.
        let mut nodes = Vec::new();
        self.host.root().access(&mut nodes);
        let slider = nodes.iter().find(|n| n.id == id && n.role == Role::Slider);
        if let (Some(node), Action::SetValue, Some(text)) = (slider, action, value.as_deref()) {
            if let (Ok(number), Some([_, min, max, _])) = (text.parse::<f64>(), node.range) {
                let key = widgets::slider_key(&self.data, id);
                if let Some(key) = key {
                    let number = number.clamp(min, max);
                    self.data
                        .borrow_mut()
                        .acts
                        .push(Act::Set(key, number.into()));
                }
            }
            self.after(ctx, true);
            return;
        }
        let repaint = self
            .host
            .access_action(id, action, value.as_deref(), Some(ctx), &self.theme);
        self.after(ctx, repaint);
    }
}

/// The open window. Dropping it closes it and frees what it held.
pub struct SettingsWindow {
    window: FramedWindow,
    shown: bool,
}

impl SettingsWindow {
    /// Made hidden, in the middle of the primary display; it is shown with its first page.
    pub fn new(main: HWND, theme: Theme, page: &str) -> windows::core::Result<Self> {
        let monitor = ti_win::monitors::enumerate_monitors()
            .into_iter()
            .find(|m| m.is_primary);
        let (x, y) = monitor.map_or((100, 100), |m| {
            let scale = m.dpi_scale as f32;
            let work = m.work_area;
            (
                work.left + (work.width - (SIZE.0 * scale).round() as i32) / 2,
                work.top + (work.height - (SIZE.1 * scale).round() as i32) / 2,
            )
        });
        let data = Data::new(RefCell::new(Shared::default()));
        let reminders = page.eq_ignore_ascii_case("reminders");
        let view = View {
            host: WidgetHost::new(Box::new(Frame::new())),
            data,
            page: None,
            chosen: page_index(page),
            theme,
            undo: None,
            main,
            size: SIZE,
            dpi: 96,
            popup_open: false,
            focused: None,
            tip: None,
            reminders,
        };
        let window = FramedWindow::new(
            WindowOptions {
                style: WS_OVERLAPPEDWINDOW,
                class: Some("TaskIsland.Settings"),
                ..WindowOptions::new(TITLE, x, y, SIZE.0, SIZE.1)
            },
            view,
        )?;
        window.enable_access();
        ti_win::desktop::set_dark_title(window.hwnd(), !theme.light);
        Ok(Self {
            window,
            shown: false,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    fn with<R>(&self, f: impl FnOnce(&mut View) -> R) -> Option<R> {
        self.window.with_handler::<View, R>(f)
    }

    fn redraw(&self) {
        self.window.invalidate();
        self.window.update_access();
    }

    /// A new `settings_page` from the brain.
    pub fn set_page(&mut self, page: SettingsPage) {
        let _ = self.with(|view| {
            view.dpi = self.window.dpi();
            view.size = self.window.size_dips();
            view.page = Some(page);
            view.build();
        });
        if !self.shown {
            self.shown = true;
            self.window.show();
        }
        self.redraw();
    }

    /// Brings the window to the front (a second "Settings…").
    pub fn front(&self) {
        if self.shown {
            ti_win::desktop::restore(self.window.hwnd());
            self.window.show();
        }
    }

    /// Goes to a page by name.
    pub fn select(&self, page: &str) {
        let index = page_index(page);
        let _ = self.with(|view| {
            view.chosen = index;
            view.reminders = page.eq_ignore_ascii_case("reminders");
            view.build();
        });
        self.redraw();
    }

    pub fn navigate(&self, index: usize) {
        let _ = self.with(|view| {
            view.chosen = index;
            view.frame().scroll.set_scroll_y(0.0);
            view.build();
        });
        self.redraw();
    }

    pub fn set_theme(&self, theme: Theme) {
        ti_win::desktop::set_dark_title(self.window.hwnd(), !theme.light);
        let _ = self.with(|view| {
            view.theme = theme;
            view.build();
        });
        self.redraw();
    }

    pub fn set_undo(&self, undo: Option<&str>) {
        let changed = self.with(|view| {
            let changed = view.undo.as_deref() != undo;
            if changed {
                view.undo = undo.map(str::to_owned);
                view.build();
            }
            changed
        });
        if changed == Some(true) {
            self.redraw();
        }
    }

    pub fn take_acts(&self) -> Vec<Act> {
        self.with(|view| std::mem::take(&mut view.data.borrow_mut().acts))
            .unwrap_or_default()
    }

    /// The shortcut box lets the keyboard go.
    pub fn unfocus(&self) {
        let _ = self.with(|view| {
            let theme = view.theme;
            view.host.set_focus(None, None, &theme);
            view.focused = None;
            view.build();
        });
        self.redraw();
    }

    /// What became of a shortcut: an empty problem means it is in force.
    pub fn shortcut_answered(&self) {
        let problem = self
            .with(|view| view.page.as_ref().map(|p| p.hotkey_problem.clone()))
            .flatten()
            .unwrap_or_default();
        let accepted = problem.is_empty();
        let _ = self.with(|view| {
            view.data.borrow_mut().hint = problem;
            view.build();
        });
        if accepted {
            self.unfocus();
        } else {
            self.redraw();
        }
    }

    pub fn set_popup_open(&self, open: bool) {
        let _ = self.with(|view| view.popup_open = open);
    }

    /// The choices of a drop-down, the one in force, and how far the page is scrolled from them.
    pub fn choices(&self, key: &str) -> (Vec<String>, usize) {
        self.with(|view| {
            let page = view.page.as_ref();
            let options = page
                .and_then(|p| p.options.get(key))
                .cloned()
                .unwrap_or_default();
            let chosen = page
                .and_then(|p| p.values.get(key))
                .and_then(serde_json::Value::as_u64)
                .map_or(usize::MAX, |v| v as usize);
            (options, chosen)
        })
        .unwrap_or_default()
    }

    /// A place of the page (DIPs of the unscrolled page) in screen pixels.
    pub fn on_screen(&self, place: Rect) -> ti_win::PixelRect {
        let scrolled = self
            .with(|view| view.frame().scroll.scroll_y())
            .unwrap_or(0.0);
        let scale = self.window.dpi() as f32 / 96.0;
        let (left, top) = ti_win::desktop::client_origin(self.window.hwnd());
        let px = |v: f32| (v * scale).round() as i32;
        ti_win::PixelRect::new(
            left + px(place.left),
            top + px(place.top - scrolled),
            px(place.width()),
            px(place.height()),
        )
    }

    pub fn tooltip(&self) -> Option<String> {
        self.with(|view| view.tip.clone()).flatten()
    }

    pub fn update_access(&self) {
        self.window.update_access();
    }

    /// The window's picture, for `--snap-settings`.
    pub fn pixels(&self) -> Option<(u32, u32, Vec<u8>)> {
        let _ = self.window.redraw_now();
        self.window.pixels()
    }
}

fn page_index(name: &str) -> usize {
    if name.eq_ignore_ascii_case("reminders") {
        return 2;
    }
    PAGES
        .iter()
        .position(|p| p.eq_ignore_ascii_case(name))
        .unwrap_or(0)
}
