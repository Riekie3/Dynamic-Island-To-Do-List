//! The program while it runs: the brain's events change the island, one 10 ms timer moves it while something moves.
//! The island window only paints the [`Scene`]; everything that calls Windows or the brain happens outside any borrow
//! of it.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use serde_json::{Value, json};
use ti_bridge::{Answer, Ask, Bridge, Command, Event, Question, Start};
use ti_ui::access::{AccessNode, Action, Role, Tree};
use ti_ui::anim::{Animator, Ease, FRAME_TIMER_MS, Motion};
use ti_ui::graphics::{Canvas, Color, Rect, Transform2D};
use ti_ui::popup::{Date, Kind, MenuList, PopupEvent, Popups, Side, Spec, Surface};
use ti_ui::theme::{ICON_FONTS, Theme};
use ti_ui::widget::{Event as Input, WidgetId};
use ti_ui::window::{
    CursorKind, LayeredWindow, MouseButton, WindowContext, WindowHandler, WindowOptions,
};
use ti_win::PixelRect;
use ti_win::desktop;
#[cfg(any(debug_assertions, feature = "dev-tools"))]
use ti_win::message_window::handle_one_message;
use ti_win::message_window::{
    hidden_windows, kill_timer, post_message, quit, run_message_loop, set_timer,
};
use ti_win::tray::{WM_TRAY_CALLBACK, show_menu};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::WM_ENDSESSION;
use windows::Win32::UI::WindowsAndMessaging::{
    WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_POWERBROADCAST, WM_SETTINGCHANGE,
    WM_THEMECHANGED, WM_TIMECHANGE, WM_TIMER, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};
use windows::core::{Result, w};

use crate::dialogs;
use crate::island::expressions::Reaction;
use crate::island::face::{FaceRig, LifeMove};
use crate::island::host::{COMPACT_SCALE, Content, HOST_WIDTH, IslandHost, IslandState};
use crate::island::info::{self, Info};
use crate::island::place::{self, Placement};
use crate::options::Options;
use crate::panel::{Act, DatePopup, MAX_HEIGHT, PanelView, format_day};

mod alert;
mod drag;
mod focus;
mod rules;
mod settings;
mod tray;
mod window;

const WM_SESSION_CHANGE: u32 = 0x02B1;
const ANIM_TIMER: usize = 1;
const SNAP_TIMER: usize = 2;
const CYCLE_TIMER: usize = 3;
const PEEK_TIMER: usize = 4;
const ALERT_TIMER: usize = 5;
const TUCK_TIMER: usize = 6;
const COLLAPSE_TIMER: usize = 7;
const PREWARM_TIMER: usize = 8;
const PANEL_WIDTH: f32 = crate::panel::WIDTH;

/// What the island window shows.
struct Scene {
    host: IslandHost,
    panel: PanelView,
    /// The panel's height after its last layout.
    panel_height: f32,
    /// A menu or the drop-down is open: the keys are its.
    popup_open: bool,
    /// What the panel asked for, until the main window does it.
    acts: Vec<Act>,
    face: FaceRig,
    info: Info,
    theme: Theme,
    icons: &'static str,
    /// What a screen reader calls the island.
    name: String,
    scale: f32,
    /// The panel is open (or about to).
    expanded: bool,
    /// The mouse is on the island.
    inside: bool,
    /// The reminder pill, while it shows.
    alert: Option<alert::Pill>,
    pointer: crate::island::alert::Pointer,
    /// Where the button went down on the resting island (screen pixels), and whether the island is being carried.
    press: Option<(i32, i32)>,
    placing: bool,
    /// The focus pill, while a session runs; its small face.
    focus: Option<focus::Pill>,
    focus_face: FaceRig,
    /// The top task's title and its list colour, while the pill shows it.
    peek: Option<(String, String)>,
    /// The slide of a tucked notch, the peek's crossfade and the small movements of the pill.
    anim: Animator,
}

impl Scene {
    /// How far the island is slid towards its edge.
    fn tuck(&self) -> (f32, f32) {
        let at = |key| self.anim.value(key) as f32;
        (at(window::TUCK_X), at(window::TUCK_Y))
    }

    /// Whether a point of the window (DIPs) is on the island as it shows now.
    fn on_island(&self, x: f32, y: f32) -> bool {
        let (tx, ty) = self.tuck();
        let r = self.host.island_rect();
        x - tx >= r.left && x - tx < r.right && y - ty >= r.top && y - ty < r.bottom
    }

    /// Where the pill's design of width `design` lies in the window: its scale and its top left corner.
    fn pill_place(&self, design: f32) -> (f32, f32, f32) {
        let k = COMPACT_SCALE as f32;
        let host_w = self.host.host_size().0 as f32;
        let parts = self.host.content();
        let (tx, ty) = self.tuck();
        (
            k,
            (host_w - design * k) / 2.0 + parts.shift_x + tx,
            parts.shift_y + ty,
        )
    }

    /// The pill that has the buttons now: its design width, the buttons, their places and names for screen readers.
    fn pill_buttons(&self) -> Option<PillButtons<'_>> {
        match (&self.alert, &self.focus) {
            (Some(a), _) => Some((a.layout.size.0, &a.buttons, &a.layout.buttons, &a.ids)),
            (None, Some(f)) if self.host.state() == IslandState::Info => {
                Some((f.layout.size.0, &f.buttons, &f.layout.buttons, &f.ids))
            }
            _ => None,
        }
    }

    /// The button of the pill at a point of the window.
    fn pill_button(&self, x: f32, y: f32) -> Option<usize> {
        let (design, _, places, _) = self.pill_buttons()?;
        let (k, left, top) = self.pill_place(design);
        let (x, y) = ((x - left) / k, (y - top) / k);
        places
            .iter()
            .position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        let (tx, ty) = self.tuck();
        canvas.with_transform(Transform2D::translate(tx, ty), |c| self.paint_island(c));
    }

    fn paint_island(&mut self, canvas: &mut Canvas<'_>) {
        let height = self.panel_height;
        let origin = self.host.panel_origin(height);
        let (face, info, theme, icons) = (&self.face, &self.info, &self.theme, self.icons);
        let value = |key, or| self.anim.value_or(key, or) as f32;
        let moves = info::Motion {
            slide: value(window::SLIDE, 0.0),
            text_alpha: value(window::SLIDE_ALPHA, 1.0),
            nudge: value(window::NUDGE, 0.0),
            count: 1.0 - value(window::COUNT_OUT, 0.0),
        };
        let peek_in = value(window::PEEK_IN, 0.0);
        let (pill, pointer, peek) = (self.alert.as_ref(), self.pointer, self.peek.as_ref());
        let focus_pill = self.focus.as_ref();
        let focus_face = &self.focus_face;
        let panel = &mut self.panel;
        let host_w = self.host.host_size().0 as f32;
        let k = COMPACT_SCALE as f32;
        let place = |design: f32, up: f32, parts: Content| {
            Transform2D::scale(k, k).then(Transform2D::translate(
                (host_w - design * k) / 2.0 + parts.shift_x,
                parts.shift_y - up,
            ))
        };
        self.host.draw(
            canvas,
            theme,
            |c, parts| {
                if let Some(pill) = pill {
                    c.with_transform(place(pill.layout.size.0, 0.0, parts), |c| {
                        let content = crate::island::alert::Content {
                            text: &pill.text,
                            dot: pill.dot,
                            width: pill.width,
                            buttons: &pill.buttons,
                        };
                        let at = &pill.layout;
                        crate::island::alert::draw(c, theme, &content, at, pointer, parts.info);
                    });
                } else if let Some(pill) = focus_pill {
                    let at = &pill.layout;
                    let to = place(at.size.0, 0.0, parts);
                    c.with_transform(to, |c| {
                        let content = crate::island::focus::Content {
                            words: &pill.words,
                            fraction: pill.fraction,
                            buttons: &pill.buttons,
                        };
                        let see = parts.info;
                        crate::island::focus::draw(c, theme, &content, at, icons, pointer, see);
                    });
                    if let Some((x, y)) = at.face {
                        // The whole rig at 0.3.
                        let small = Transform2D::scale(0.3, 0.3)
                            .then(Transform2D::translate(x, y))
                            .then(to);
                        focus_face.draw(c, small, parts.info);
                    }
                } else {
                    c.with_transform(place(info::SIZE.0, 0.0, parts), |c| {
                        info::draw(c, theme, info, icons, moves, parts.info);
                        if let Some((title, colour)) = peek {
                            let dot = crate::panel::colour(colour);
                            info::draw_peek(c, title, dot, peek_in * parts.info);
                        }
                    });
                }
                if parts.panel > 0.0 {
                    let all = parts.clip;
                    c.with_opacity_layer(parts.panel, all, |c| {
                        let to = Transform2D::translate(origin.0, origin.1 + parts.panel_slide);
                        c.with_transform(to, |c| panel.paint(c, theme));
                    });
                }
            },
            |c, parts| {
                // The rig's own pill starts at y = 4.
                face.draw(
                    c,
                    place(crate::island::face::FRAME.0, 4.0 * k, parts),
                    parts.face,
                );
            },
        );
    }
}

/// A screen reader pressed the island.
const WM_ISLAND_CLICK: u32 = 0x8000 + 0x210;
/// The panel has something for the main window to do.
const WM_PANEL_ACTS: u32 = 0x8000 + 0x211;
/// A pop-up of the island has news (its `WM_POPUP`, passed on).
const WM_POPUP_NEWS: u32 = 0x8000 + 0x212;
/// A key or character for the open pop-up: `wparam` is it, `lparam` 1 for a character.
const WM_POPUP_KEY: u32 = 0x8000 + 0x213;
/// The mouse came onto the resting island, or left it.
const WM_ISLAND_ENTER: u32 = 0x8000 + 0x215;
const WM_ISLAND_LEAVE: u32 = 0x8000 + 0x216;
/// The open panel is no longer the active window.
const WM_ISLAND_AWAY: u32 = 0x8000 + 0x217;
/// Alt+F4: the panel closes, the program stays.
const WM_ISLAND_CLOSE: u32 = 0x8000 + 0x218;
/// A reminder pill was accepted.
const WM_ISLAND_ALERT: u32 = 0x8000 + 0x219;
/// A button of the reminder pill: `wparam` is its place.
const WM_ISLAND_BUTTON: u32 = 0x8000 + 0x21a;
/// Test builds: a script holds the pointer on the island (1) or takes it away (0), without the real mouse.
#[cfg(any(debug_assertions, feature = "dev-tools"))]
const WM_ISLAND_TEST_HOVER: u32 = 0x8000 + 0x2f0;
/// The resting island is picked up, carried (`wparam`, `lparam`: how far, in pixels) and put down (`wparam` 0: cancelled).
const WM_ISLAND_PICKED: u32 = 0x8000 + 0x21b;
const WM_ISLAND_CARRIED: u32 = 0x8000 + 0x21c;
const WM_ISLAND_PUT: u32 = 0x8000 + 0x21d;
/// A press that moves less than this is a click (screen pixels).
const DRAG_FROM: i32 = 6;
/// The island's window changed its DPI (it has handled it already).
const WM_ISLAND_DPI: u32 = 0x8000 + 0x220;
/// Input changed something in the panel: screen readers are told.
const WM_PANEL_ACCESS: u32 = 0x8000 + 0x21f;
/// The panel's tooltip changed.
const WM_PANEL_TIP: u32 = 0x8000 + 0x214;

/// A pill's design width, its buttons, their places and their names for screen readers.
type PillButtons<'a> = (
    f32,
    &'a [crate::island::alert::Button],
    &'a [Rect],
    &'a [WidgetId],
);

struct View {
    scene: Rc<RefCell<Scene>>,
    main: HWND,
    id: WidgetId,
    /// The tooltip the main window was last told about.
    tip: bool,
}

impl View {
    fn post(&self, message: u32, w: usize, l: isize) {
        let _ = post_message(self.main, message, WPARAM(w), LPARAM(l));
    }

    /// The mouse on the resting island: enter, leave and the pill's buttons.
    fn island_mouse(&self, ctx: &WindowContext, at: Option<(f32, f32)>, pressed: Option<bool>) {
        let Ok(mut scene) = self.scene.try_borrow_mut() else {
            return;
        };
        // While it is carried the mouse belongs to the drag.
        if scene.expanded || scene.placing {
            return;
        }
        let inside = at.is_some_and(|(x, y)| scene.on_island(x, y));
        if inside != scene.inside {
            scene.inside = inside;
            let message = if inside {
                WM_ISLAND_ENTER
            } else {
                WM_ISLAND_LEAVE
            };
            self.post(message, 0, 0);
        }
        let over = at.and_then(|(x, y)| scene.pill_button(x, y));
        let held = pressed.unwrap_or(scene.pointer.pressed) && inside;
        if (over, held) != (scene.pointer.over, scene.pointer.pressed) {
            scene.pointer = crate::island::alert::Pointer {
                over,
                pressed: held,
            };
            if scene.pill_buttons().is_some() {
                ctx.invalidate();
            }
        }
    }

    /// The screen pixel under a point of the window.
    fn on_screen(&self, ctx: &WindowContext, x: f32, y: f32) -> (i32, i32) {
        let at = desktop::window_rect(ctx.hwnd());
        let scale = self.scene.try_borrow().map_or(1.0, |s| s.scale);
        (
            at.left + (x * scale).round() as i32,
            at.top + (y * scale).round() as i32,
        )
    }

    /// A press on the resting island, not on a button of its pill, may become a drag.
    fn press(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        let at = self.on_screen(ctx, x, y);
        let Ok(mut scene) = self.scene.try_borrow_mut() else {
            return;
        };
        scene.press = None;
        if !scene.expanded
            && scene.alert.is_none()
            && scene.tuck() == (0.0, 0.0)
            && scene.on_island(x, y)
            && scene.pill_button(x, y).is_none()
        {
            // The mouse is held from the press on, so a quick flick that leaves the pill still drags.
            scene.press = Some(at);
            drop(scene);
            ctx.set_capture();
        }
    }

    /// True while the island is being carried: the move is the drag's.
    fn carry(&mut self, ctx: &WindowContext, x: f32, y: f32) -> bool {
        let at = self.on_screen(ctx, x, y);
        let Ok(mut scene) = self.scene.try_borrow_mut() else {
            return false;
        };
        let Some(from) = scene.press else {
            return false;
        };
        let (dx, dy) = (at.0 - from.0, at.1 - from.1);
        if !scene.placing {
            if dx * dx + dy * dy < DRAG_FROM * DRAG_FROM || scene.expanded || scene.alert.is_some()
            {
                return false;
            }
            scene.placing = true;
            self.post(WM_ISLAND_PICKED, 0, 0);
        }
        self.post(WM_ISLAND_CARRIED, dx as usize, dy as isize);
        true
    }

    /// The button came up, or the mouse was taken away. `Some(true)` when that ended a drag, `Some(false)` when the
    /// island had only been pressed.
    fn put(&mut self, keep: bool) -> Option<bool> {
        let Ok(mut scene) = self.scene.try_borrow_mut() else {
            return None;
        };
        scene.press.take()?;
        if !std::mem::take(&mut scene.placing) {
            return Some(false);
        }
        self.post(WM_ISLAND_PUT, usize::from(keep), 0);
        Some(true)
    }

    fn open(&self) -> bool {
        self.scene.try_borrow().is_ok_and(|s| s.expanded)
    }

    /// Hands an event to the open panel; `point` is moved into the panel's own coordinates.
    fn panel(
        &mut self,
        ctx: &WindowContext,
        point: Option<(f32, f32)>,
        make: impl FnOnce(f32, f32) -> Input,
    ) {
        let Ok(mut scene) = self.scene.try_borrow_mut() else {
            return;
        };
        let scene = &mut *scene;
        if scene.host.state() != IslandState::Panel {
            return;
        }
        let origin = scene.host.panel_origin(scene.panel_height);
        let (x, y) = point.map_or((0.0, 0.0), |(x, y)| (x - origin.0, y - origin.1));
        if point.is_some() {
            ctx.set_cursor(scene.panel.cursor_at(x, y));
        }
        let (repaint, acts) = scene.panel.event(make(x, y), Some(ctx), &scene.theme);
        if repaint {
            ctx.invalidate();
            self.post(WM_PANEL_ACCESS, 0, 0);
        }
        let tip = scene.panel.tooltip().is_some();
        if tip != std::mem::replace(&mut self.tip, tip) {
            self.post(WM_PANEL_TIP, 0, 0);
        }
        if !acts.is_empty() {
            scene.acts.extend(acts);
            self.post(WM_PANEL_ACTS, 0, 0);
        }
    }

    fn popup_open(&self) -> bool {
        self.scene.try_borrow().is_ok_and(|s| s.popup_open)
    }
}

impl WindowHandler for View {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        if let Ok(mut scene) = self.scene.try_borrow_mut() {
            trace("frame");
            scene.paint(canvas);
        }
    }

    fn mouse_move(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        if self.carry(ctx, x, y) {
            return;
        }
        self.island_mouse(ctx, Some((x, y)), None);
        self.panel(ctx, Some((x, y)), |x, y| Input::MouseMove { x, y });
    }

    fn dpi_changed(&mut self, _ctx: &WindowContext, _dpi: u32) {
        self.post(WM_ISLAND_DPI, 0, 0);
    }

    fn capture_changed(&mut self, ctx: &WindowContext) {
        self.put(false);
        // Something else took the mouse: the drag is over.
        if let Ok(mut scene) = self.scene.try_borrow_mut()
            && scene.panel.dragging()
        {
            scene.panel.cancel_drag();
            ctx.invalidate();
        }
    }

    fn mouse_leave(&mut self, ctx: &WindowContext) {
        self.island_mouse(ctx, None, Some(false));
        self.panel(ctx, None, |_, _| Input::MouseLeave);
    }

    fn mouse_down(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        if button == MouseButton::Left {
            self.island_mouse(ctx, Some((x, y)), Some(true));
            self.press(ctx, x, y);
        }
        let modifiers = ctx.modifiers();
        self.panel(ctx, Some((x, y)), |x, y| Input::MouseDown {
            button,
            x,
            y,
            modifiers,
        });
    }

    fn mouse_up(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        if button == MouseButton::Left && !self.open() {
            let pressed = self.put(true);
            if pressed.is_some() {
                ctx.release_capture();
            }
            // A drag is not a click.
            if pressed == Some(true) {
                return;
            }
            self.island_mouse(ctx, Some((x, y)), Some(false));
            if let Ok(scene) = self.scene.try_borrow()
                && scene.on_island(x, y)
            {
                match scene.pill_button(x, y) {
                    Some(i) => self.post(WM_ISLAND_BUTTON, i, 0),
                    None => self.post(WM_ISLAND_CLICK, 0, 0),
                }
            }
        }
        let modifiers = ctx.modifiers();
        self.panel(ctx, Some((x, y)), |x, y| Input::MouseUp {
            button,
            x,
            y,
            modifiers,
        });
    }

    fn mouse_double_click(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        let modifiers = ctx.modifiers();
        self.panel(ctx, Some((x, y)), |x, y| Input::MouseDoubleClick {
            button,
            x,
            y,
            modifiers,
        });
    }

    fn mouse_wheel(&mut self, ctx: &WindowContext, delta: i32, x: f32, y: f32) {
        self.panel(ctx, Some((x, y)), |x, y| Input::MouseWheel { delta, x, y });
    }

    fn key_down(&mut self, ctx: &WindowContext, vk: u32) {
        if self.popup_open() {
            self.post(WM_POPUP_KEY, vk as usize, 0);
            return;
        }
        let modifiers = ctx.modifiers();
        self.panel(ctx, None, |_, _| Input::KeyDown { vk, modifiers });
    }

    fn char_input(&mut self, ctx: &WindowContext, ch: char) {
        if self.popup_open() {
            self.post(WM_POPUP_KEY, ch as usize, 1);
            return;
        }
        self.panel(ctx, None, |_, _| Input::Char(ch));
    }

    fn timer(&mut self, ctx: &WindowContext, id: usize) {
        self.panel(ctx, None, |_, _| Input::Timer(id));
    }

    fn deactivated(&mut self, _ctx: &WindowContext) {
        self.post(WM_ISLAND_AWAY, 0, 0);
    }

    fn cursor_at(&self, x: f32, y: f32) -> CursorKind {
        let over = self
            .scene
            .try_borrow()
            .is_ok_and(|s| !s.expanded && s.pill_button(x, y).is_some());
        if over {
            CursorKind::Hand
        } else {
            CursorKind::Arrow
        }
    }

    fn raw_message(
        &mut self,
        _ctx: &WindowContext,
        msg: u32,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Option<LRESULT> {
        if msg == WM_CLOSE {
            self.post(WM_ISLAND_CLOSE, 0, 0);
            return Some(LRESULT(0));
        }
        #[cfg(any(debug_assertions, feature = "dev-tools"))]
        if msg == WM_ISLAND_TEST_HOVER {
            self.post(msg, wparam.0, 0);
            return Some(LRESULT(0));
        }
        (msg == ti_ui::popup::WM_POPUP).then(|| {
            self.post(WM_POPUP_NEWS, wparam.0, 0);
            LRESULT(0)
        })
    }

    fn accessibility(&mut self) -> Option<Tree> {
        let scene = self.scene.try_borrow().ok()?;
        let (tx, ty) = scene.tuck();
        let mut island = scene.host.island_rect();
        island = Rect::new(
            island.left + tx,
            island.top + ty,
            island.right + tx,
            island.bottom + ty,
        );
        let mut node = AccessNode::new(
            self.id,
            Role::Button,
            scene.name.clone(),
            Rect::new(island.left, island.top, island.right, island.bottom),
        );
        // The open panel is a place with things in it, not a button.
        let mut nodes = Vec::new();
        if scene.host.state() == IslandState::Panel {
            node.role = Role::Group;
            let origin = scene.host.panel_origin(scene.panel_height);
            scene.panel.access(&mut nodes);
            for n in &mut nodes {
                let b = n.bounds;
                n.bounds = Rect::new(
                    b.left + origin.0,
                    b.top + origin.1,
                    b.right + origin.0,
                    b.bottom + origin.1,
                );
            }
        }
        if let Some((design, buttons, places, ids)) =
            scene.pill_buttons().filter(|_| !scene.expanded)
        {
            let (k, left, top) = scene.pill_place(design);
            for ((button, r), id) in buttons.iter().zip(places).zip(ids) {
                let bounds = Rect::new(
                    left + r.left * k,
                    top + r.top * k,
                    left + r.right * k,
                    top + r.bottom * k,
                );
                nodes.push(AccessNode::new(
                    *id,
                    Role::Button,
                    button.name.clone(),
                    bounds,
                ));
            }
        }
        nodes.insert(0, node);
        Some(Tree {
            name: "TaskIsland".into(),
            nodes,
            scale: scene.scale,
        })
    }

    fn access_action(
        &mut self,
        ctx: &WindowContext,
        id: WidgetId,
        action: Action,
        value: Option<String>,
    ) {
        if id == self.id {
            if action == Action::Click {
                self.post(WM_ISLAND_CLICK, 0, 0);
            }
            return;
        }
        let Ok(mut scene) = self.scene.try_borrow_mut() else {
            return;
        };
        let scene = &mut *scene;
        let pill_button = scene
            .pill_buttons()
            .and_then(|(.., ids)| ids.iter().position(|b| *b == id));
        if let Some(i) = pill_button {
            if action == Action::Click {
                self.post(WM_ISLAND_BUTTON, i, 0);
            }
            return;
        }
        let (repaint, acts) =
            scene
                .panel
                .access_action(id, action, value.as_deref(), Some(ctx), &scene.theme);
        if repaint {
            ctx.invalidate();
        }
        if !acts.is_empty() {
            scene.acts.extend(acts);
            self.post(WM_PANEL_ACTS, 0, 0);
        }
    }
}

struct App {
    /// Only for questions and events, which never open a dialog. Commands go through [`App::send`].
    bridge: Bridge,
    main: HWND,
    window: Rc<LayeredWindow>,
    scene: Rc<RefCell<Scene>>,
    popups: Popups,
    options: Options,
    motion: Motion,
    mascot: bool,
    accent_windows: bool,
    light: bool,
    living: window::Living,
    alerts: alert::Alerts,
    window_width: f64,
    sleepy: bool,
    drag: Option<drag::Drag>,
    tray: tray::Tray,
    settings: Option<settings::Open>,
    /// The text of the undo bar, which the Settings window shows too.
    undo: Option<String>,
    exiting: bool,
    exit_code: i32,
    expanded: bool,
    /// A `--demo` holds the island: the brain's faces are left out.
    held: bool,
    placement: Option<Placement>,
    shown: bool,
    ready: bool,
    cycles_left: u32,
    frames: (u32, Instant),
    /// Pictures made by the frame timer, for the checks.
    drawn: u32,
}

thread_local! {
    /// A message about a failed start has been shown.
    static TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The data folder, and how many of the brain's "open folder" events were already carried out.
    static ROOT: std::cell::OnceCell<PathBuf> = const { std::cell::OnceCell::new() };
    static NOTICE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static OPENED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static BRIDGE: std::cell::Cell<Option<Bridge>> = const { std::cell::Cell::new(None) };
    static TODO: RefCell<Vec<Todo>> = const { RefCell::new(Vec::new()) };
    static DIALOG_DEMO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DRAIN_LATER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// A reminder may be a pill now: what [`ask`] answers without touching the program.
    pub(super) static CAN_PILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static INCOMING: RefCell<Vec<alert::Notice>> = const { RefCell::new(Vec::new()) };
    static MAIN: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

/// What is done after the borrow of the program has ended, in this order.
enum Todo {
    /// A command for the brain; the events it makes are read right after it.
    Send(String),
    /// The next part of something that needs the brain's news first.
    Then(fn(&mut App)),
}

/// Does `f` with the program, then sends what `f` had for the brain. A command can run a whole dialog with its own
/// message loop, so the brain only gets one while nothing is borrowed: timers, clicks and reminders go on meanwhile.
fn with_app(f: impl FnOnce(&mut App)) {
    if borrowed(f) {
        settle();
    }
}

/// False when the program is in use further up the stack: Windows can send a notice in the middle of a call. Its events
/// are then read as soon as that call is over.
fn borrowed(f: impl FnOnce(&mut App)) -> bool {
    APP.with(|app| {
        let Ok(mut app) = app.try_borrow_mut() else {
            DRAIN_LATER.set(true);
            return false;
        };
        if let Some(app) = app.as_mut() {
            f(app);
        }
        true
    })
}

/// Empties [`TODO`]. A dialog inside a command comes here again from its own loop and finds only what is new.
fn settle() {
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    loop {
        let batch = TODO.take();
        let mut news = DRAIN_LATER.take();
        if batch.is_empty() && !news {
            return;
        }
        for todo in batch {
            match todo {
                Todo::Send(command) => {
                    bridge.send_text(&command);
                    news = true;
                }
                Todo::Then(next) => {
                    if std::mem::take(&mut news) {
                        borrowed(App::drain);
                    }
                    borrowed(next);
                }
            }
        }
        if news {
            borrowed(App::drain);
        }
    }
}

/// `StartupFailureDialog.Ask`: the database could not be opened. Nothing is changed until the user picks one.
fn start_failure(details: &str) -> &'static str {
    TOLD.set(true);
    let chosen = desktop::task_dialog(
        "TaskIsland can't open your tasks",
        "The task database could not be opened. Another program may be using it, or the file may be damaged. Nothing \
         has been changed or deleted.\n\nYou can look at the data folder, restore a backup (the current file is kept in \
         the Backups folder), or exit and try again later.",
        Some(details),
        true,
        &["Open data folder", "Restore from backup\u{2026}", "Exit"],
    );
    match chosen {
        Some(0) => {
            // Now, not from the brain's event: that is only read once the start is over.
            if let Some(root) = ROOT.with(|r| r.get().cloned()) {
                let _ = desktop::open_folder(&root);
                OPENED.set(OPENED.get() + 1);
            }
            "open_folder"
        }
        Some(1) => "restore",
        _ => "exit",
    }
}

/// The Windows open dialog for the brain. The filter is WPF's: "Name (*.db)|*.db".
/// What the brain says is wrong with a list name typed in the list editor.
fn name_error(name: &str) -> Option<String> {
    let bridge = BRIDGE.get()?;
    let answer = bridge.query(&Question::ListName { name })?;
    answer.get("error")?.as_str().map(str::to_owned)
}

/// The dialogs the brain asks for.
fn ask(question: Ask) -> Answer {
    match question {
        Ask::StartFailure { details } => Answer::Startup {
            choice: start_failure(&details).into(),
        },
        Ask::StartInfo {
            heading,
            text,
            error,
        } => {
            desktop::task_dialog(&heading, &text, None, error, &["OK"]);
            Answer::Ok { ok: true }
        }
        Ask::OpenFile(request) => Answer::File {
            path: dialogs::open_file(&request),
        },
        Ask::SaveFile(request) => Answer::File {
            path: dialogs::save_file(&request),
        },
        Ask::Alert {
            id,
            text,
            list,
            buttons,
            ..
        } => {
            let shown = CAN_PILL.get();
            if shown {
                INCOMING.with_borrow_mut(|waiting| {
                    waiting.push(alert::Notice {
                        id,
                        text,
                        list,
                        buttons,
                    });
                });
                // Answered at once; the pill opens when the brain's call is over.
                let main = HWND(MAIN.get() as *mut _);
                let _ = post_message(main, WM_ISLAND_ALERT, WPARAM(0), LPARAM(0));
            }
            Answer::Alert { shown }
        }
        #[cfg(any(debug_assertions, feature = "dev-tools"))]
        Ask::Confirm { .. } if DIALOG_DEMO.get() => {
            demo_dialog();
            Answer::Ok { ok: false }
        }
        Ask::Confirm {
            title,
            message,
            button,
            danger,
        } => Answer::Ok {
            ok: dialogs::confirm(title, message, button, danger),
        },
        Ask::Info { title, message } => {
            dialogs::info(title, message);
            Answer::Ok { ok: true }
        }
        Ask::Choose {
            title,
            message,
            buttons,
        } => Answer::Choice {
            index: dialogs::choose(title, message, buttons),
        },
        Ask::EditList {
            title,
            button,
            name,
            color,
        } => {
            let chosen = dialogs::edit_list(title, button, name, color, &name_error);
            let ok = chosen.is_some();
            let (name, color) = chosen.unwrap_or_default();
            Answer::List { ok, name, color }
        }
        Ask::DeleteList { name, count, lists } => {
            let (ok, move_to) = dialogs::delete_list(&name, count, lists);
            Answer::DeleteList { ok, move_to }
        }
    }
}

/// `--demo dialog`: stands in for a dialog with its own message loop, and counts what the island does meanwhile.
#[cfg(any(debug_assertions, feature = "dev-tools"))]
fn demo_dialog() {
    with_app(|a| {
        a.drawn = 0;
        a.react(Reaction::Excited);
    });
    let end = Instant::now() + std::time::Duration::from_millis(1500);
    // The animation timer keeps it from waiting for long.
    while Instant::now() < end && handle_one_message() {}
    with_app(|a| {
        a.log(&format!(
            "a dialog was open: {} frames drawn meanwhile",
            a.drawn
        ))
    });
}

/// Test builds with `TASKISLAND_TRACE=<file>`: a line for every picture drawn, every time the brain is woken and every
/// start and stop of a repeating timer, so that a script can see the island at rest do nothing.
fn trace(what: &str) {
    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    {
        static TO: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        let to = TO.get_or_init(|| std::env::var_os("TASKISLAND_TRACE").map(Into::into));
        if let Some(to) = to {
            use std::io::Write;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(to);
            if let Ok(mut file) = file {
                let _ = writeln!(file, "{what}");
            }
        }
    }
    #[cfg(not(any(debug_assertions, feature = "dev-tools")))]
    let _ = what;
}

/// The frame timer, on or off.
fn frame_timer(main: HWND, on: bool) {
    thread_local!(static RUNS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if RUNS.replace(on) != on {
        trace(if on {
            "timer frames on"
        } else {
            "timer frames off"
        });
    }
    if on {
        set_timer(main, ANIM_TIMER, FRAME_TIMER_MS);
    } else {
        kill_timer(main, ANIM_TIMER);
    }
}

/// The mouse on the tray icon. The menu has its own message loop, so nothing is borrowed while it is open.
fn tray_news(owner: HWND, message: u32) {
    let mut menu = None;
    with_app(|a| {
        if a.tray_mouse(message) {
            menu = Some(a.tray_menu());
        }
    });
    if let Some(chosen) = menu.and_then(|lines| show_menu(owner, &lines)) {
        with_app(|a| a.tray_chosen(chosen));
    }
}

/// What the hidden windows are told.
fn heard(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) {
    let bridge = BRIDGE.get();
    // The shell's full-screen notice comes to the second window, under a number made at run time: all of it goes on.
    if hwnd.0 as isize == NOTICE.get() {
        if let Some(b) = bridge {
            b.message(hwnd, msg, w, l);
            with_app(App::drain);
        }
        return;
    }
    match msg {
        ti_bridge::WM_BRIDGE_WAKE => {
            if let Some(b) = bridge {
                trace("pump");
                b.pump();
                with_app(App::drain);
            }
        }
        WM_TIMER if w.0 == ti_bridge::BRIDGE_TIMER_ID => {
            if let Some(b) = bridge {
                trace("pump (timer)");
                b.pump();
                with_app(App::drain);
            }
        }
        WM_TIMER if w.0 == ANIM_TIMER => with_app(App::frame),
        WM_TIMER if w.0 == SNAP_TIMER => with_app(App::snap),
        crate::settings::WM_SETTINGS => with_app(|a| a.settings_news(w.0, l.0)),
        WM_PANEL_ACTS => with_app(App::panel_acts),
        WM_PANEL_ACCESS => with_app(|a| a.window.update_access()),
        WM_POPUP_NEWS => with_app(App::popup_news),
        WM_POPUP_KEY => with_app(|a| a.popup_key(w.0 as u32, l.0 != 0)),
        WM_PANEL_TIP => with_app(App::panel_tip),
        WM_TIMER if w.0 == CYCLE_TIMER => with_app(App::cycle),
        WM_TIMER if w.0 == PEEK_TIMER => with_app(App::start_peek),
        WM_TIMER if w.0 == ALERT_TIMER => with_app(App::alert_due),
        WM_TIMER if w.0 == TUCK_TIMER => with_app(App::tuck_due),
        WM_TIMER if w.0 == COLLAPSE_TIMER => with_app(App::auto_collapse_due),
        WM_TIMER if w.0 == PREWARM_TIMER => with_app(App::prewarm),
        WM_ISLAND_CLICK => with_app(App::click),
        WM_ISLAND_ENTER => with_app(App::mouse_entered),
        WM_ISLAND_LEAVE => with_app(App::mouse_left),
        WM_ISLAND_AWAY => with_app(App::deactivated),
        WM_TRAY_CALLBACK => tray_news(hwnd, l.0 as u32),
        // Windows shuts down or signs out: save and let go before the process is ended.
        WM_ENDSESSION if w.0 != 0 => {
            with_app(App::remove_tray);
            if let Some(b) = bridge {
                b.shutdown(0);
            }
            quit(0);
        }
        WM_ISLAND_PICKED => with_app(App::drag_begin),
        WM_ISLAND_CARRIED => with_app(|a| a.drag_move(w.0 as i32, l.0 as i32)),
        WM_ISLAND_PUT => with_app(|a| a.drag_end(w.0 != 0)),
        WM_ISLAND_CLOSE => with_app(App::collapse),
        WM_ISLAND_ALERT => with_app(App::alerts_asked),
        WM_ISLAND_BUTTON => with_app(|a| {
            if a.alerts.shown() {
                a.alert_button(w.0);
            } else {
                a.focus_button(w.0);
            }
        }),
        // The other way round from the rest: the window has rescaled itself first; then the brain has it placed.
        WM_ISLAND_DPI => {
            if let Some(b) = bridge {
                b.message(hwnd, WM_DPICHANGED, WPARAM(0), LPARAM(0));
                with_app(App::drain);
            }
        }
        #[cfg(any(debug_assertions, feature = "dev-tools"))]
        WM_ISLAND_TEST_HOVER => with_app(|a| a.test_hover(w.0 != 0)),
        WM_HOTKEY | WM_POWERBROADCAST | WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_SETTINGCHANGE
        | WM_THEMECHANGED | WM_SESSION_CHANGE => {
            if let Some(b) = bridge {
                b.message(hwnd, msg, w, l);
                with_app(App::drain);
            }
        }
        // Explorer has started again: the brain's code asks for the tray icon to be added again.
        _ if msg == taskbar_created() => {
            if let Some(b) = bridge {
                b.message(hwnd, msg, w, l);
                with_app(App::drain);
            }
        }
        _ => {}
    }
}

fn taskbar_created() -> u32 {
    static MESSAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MESSAGE.get_or_init(|| desktop::registered_message(w!("TaskbarCreated")))
}

/// `MotionPolicy.Fast`, `Normal`, `MorphExpand` and `MorphCollapse`.
fn motion_of(reduced: bool, animations: bool) -> Motion {
    let morph = |ms| match (animations, reduced) {
        (false, _) => 0,
        (true, true) => 120,
        (true, false) => ms,
    };
    let (fast, normal) = if reduced { (0, 0) } else { (120, 200) };
    Motion::from_millis(reduced, fast, normal, morph(260), morph(180))
}

pub fn run(root: PathBuf, options: Options) -> Result<i32> {
    std::mem::forget(ti_win::com::ComApartment::init_apartment()?);
    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    if options.demo.as_deref() == Some("gallery") {
        return crate::gallery::run(&options);
    }
    // One owns the timers, Windows' notices are sent to the other. Both are top-level windows.
    let [main] = hidden_windows(w!("TaskIsland.Main"), heard)?;
    let [notice] = hidden_windows(w!("TaskIsland.Notice"), heard)?;
    let mut wanted = json!({
        "root": root,
        "test_root": !cfg!(feature = "final-identity") || std::env::var_os("TASKISLAND_ROOT").is_some(),
        "version": env!("CARGO_PKG_VERSION"),
        "startup": options.startup,
        "hwnd": main.0 as isize,
        "notice_hwnd": notice.0 as isize,
    });
    if crate::options::DEV {
        wanted["debug"] = options.debug();
    }
    ROOT.with(|r| {
        let _ = r.set(root.clone());
    });
    MAIN.set(main.0 as isize);
    NOTICE.set(notice.0 as isize);
    let session = desktop::session_notices(main);
    // A reminder found during the start may be a pill: the island is about to be shown.
    CAN_PILL.set(true);
    let (bridge, start) = Bridge::start(main, &wanted, ask)?;
    BRIDGE.set(Some(bridge));
    if !session {
        bridge.send(&Command::Log {
            text: "lock and unlock notices are not available",
        });
    }
    match start {
        Start::Running => {}
        Start::AlreadyRunning => return Ok(0),
        Start::Failed => {
            if !TOLD.get() {
                crate::error_box("TaskIsland could not start. The details are in the Logs folder.");
            }
            return Ok(1);
        }
    }
    // Only now: a second start has nothing to draw, and ends before there is anything to take down.
    let mut scene = Scene {
        host: IslandHost::new(),
        panel: PanelView::new(),
        panel_height: 0.0,
        popup_open: false,
        acts: Vec::new(),
        face: FaceRig::new(),
        info: Info::default(),
        theme: Theme::dark(),
        icons: ti_ui::text::installed_font(&ICON_FONTS),
        name: "TaskIsland".into(),
        scale: 1.0,
        expanded: false,
        inside: false,
        alert: None,
        focus: None,
        press: None,
        placing: false,
        focus_face: {
            let mut face = FaceRig::new();
            face.show(Reaction::Focused, false, None, false, Instant::now());
            face
        },
        pointer: crate::island::alert::Pointer::default(),
        peek: None,
        anim: Animator::new(),
    };
    scene
        .face
        .show_mini(false, false, None, false, Instant::now());
    let scene = Rc::new(RefCell::new(scene));
    let window = Rc::new(LayeredWindow::new(
        WindowOptions {
            ex_style: WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class: Some("TaskIsland.Island"),
            ..WindowOptions::new("TaskIsland", 0, 0, HOST_WIDTH as f32, 64.0)
        },
        View {
            scene: scene.clone(),
            main,
            id: WidgetId::next(),
            tip: false,
        },
    )?);
    window.enable_access();
    place::apply_island_styles(window.hwnd());
    let popups = Popups::new(window.hwnd());

    let app = App {
        bridge,
        main,
        window,
        scene,
        popups,
        options,
        motion: Motion::default(),
        mascot: true,
        accent_windows: false,
        light: false,
        living: window::Living::default(),
        alerts: alert::Alerts::default(),
        window_width: HOST_WIDTH,
        sleepy: false,
        drag: None,
        tray: tray::Tray::default(),
        settings: None,
        undo: None,
        exiting: false,
        exit_code: 0,
        expanded: false,
        held: false,
        placement: None,
        shown: false,
        ready: false,
        cycles_left: 0,
        frames: (0, Instant::now()),
        drawn: 0,
    };
    APP.set(Some(app));
    if let Some(delay) = APP.with_borrow(|a| {
        a.as_ref().and_then(|a| {
            a.options
                .snap
                .as_ref()
                .or(a.options.snap_settings.as_ref())
                .map(|_| a.options.snap_delay_ms.unwrap_or(2200))
        })
    }) {
        set_timer(main, SNAP_TIMER, delay);
    }
    with_app(App::drain);

    let code = run_message_loop();
    // The icon is gone already after Exit; after anything else it goes now. Then the brain saves and lets go.
    with_app(App::remove_tray);
    bridge.shutdown(code);
    std::mem::forget(APP.take());
    Ok(code)
}

impl App {
    fn log(&self, text: &str) {
        self.send(&Command::Log { text });
    }

    /// Sends a command to the brain once the program is no longer borrowed.
    fn send(&self, command: &Command<'_>) {
        if let Ok(text) = serde_json::to_string(command) {
            self.send_text(text);
        }
    }

    fn send_text(&self, command: String) {
        TODO.with_borrow_mut(|t| t.push(Todo::Send(command)));
    }

    /// Goes on with `next` after the commands so far, with their events read.
    fn then(&self, next: fn(&mut App)) {
        TODO.with_borrow_mut(|t| t.push(Todo::Then(next)));
    }

    fn drain(&mut self) {
        loop {
            let events = self.bridge.events();
            if events.is_empty() {
                break;
            }
            for event in events {
                self.on(event);
            }
        }
        // After the whole batch: the settings and the panel come with "ready", and the demo needs them.
        if !self.shown && self.ready {
            self.show_first();
            self.alerts_asked();
            if let Some(demo) = self.options.demo.clone() {
                self.demo(&demo);
            }
            if self.options.settings.is_some() || self.options.snap_settings.is_some() {
                let page = self.options.settings.clone().unwrap_or_default();
                self.open_settings(&page);
            }
        }
    }

    fn on(&mut self, event: Event) {
        match event {
            Event::Ready => self.ready = true,
            Event::Panel(panel) => {
                let pill = panel.pill.clone();
                let panel_focus = panel.bars.focus.clone();
                self.undo = panel.bars.undo.as_ref().map(|u| u.text.clone());
                if let Some(open) = &self.settings {
                    open.window.set_undo(self.undo.as_deref());
                }
                self.tray.count.clone_from(&pill.text);
                self.tray.all_done = pill.all_done;
                self.tray.update.clone_from(&pill.update);
                self.update_tray();
                self.living.top = pill
                    .top_task
                    .clone()
                    .map(|title| (title, pill.top_task_color.clone()));
                {
                    let mut scene = self.scene.borrow_mut();
                    // A new count comes up from below once.
                    if scene.info.text != pill.text
                        && scene.host.state() == IslandState::Info
                        && !self.motion.reduced
                    {
                        let fast = self.motion.fast.as_secs_f64() * 1000.0;
                        let now = Instant::now();
                        let slide = [(0.0, 6.0), (fast, 0.0)];
                        scene
                            .anim
                            .keys(window::SLIDE, &slide, Ease::Decelerate, now);
                        let alpha = [(0.0, 0.0), (fast, 1.0)];
                        scene
                            .anim
                            .keys(window::SLIDE_ALPHA, &alpha, Ease::Decelerate, now);
                    }
                    let theme = scene.theme;
                    scene.panel.update(*panel, &theme);
                    scene.info = Info {
                        text: pill.text,
                        fraction: pill.fraction,
                        has_overdue: pill.has_overdue,
                    };
                    if !self.expanded
                        && self.living.focus.is_none()
                        && scene.host.state() != IslandState::Reaction
                        && scene.alert.is_none()
                        && scene.peek.is_none()
                    {
                        scene.name = format!("TaskIsland: {}", scene.info.text);
                    }
                }
                self.focus_changed(panel_focus);
                self.fit_panel();
                // What just arrived may move: start the frames too.
                self.kick();
            }
            Event::Settings { values } => self.settings(&values),
            Event::Motion {
                reduced,
                animations,
            } => self.motion = motion_of(reduced, animations),
            Event::Appearance { light } => {
                self.light = light;
                self.theme();
            }
            Event::RowLeave { id, kind, token } => {
                let slides = self.expanded
                    && self.scene.borrow_mut().panel.leave(
                        id,
                        kind.eq_ignore_ascii_case("delete"),
                        token,
                    );
                if slides {
                    self.kick();
                } else {
                    self.send(&Command::LeaveDone { token });
                }
            }
            Event::FocusSearch => {
                let mut scene = self.scene.borrow_mut();
                let theme = scene.theme;
                scene.panel.focus_search(&theme);
                drop(scene);
                self.redraw();
            }
            Event::Shake => {
                self.scene.borrow_mut().panel.shake();
                self.kick();
            }
            Event::Face {
                name,
                small,
                ended,
                hover,
            } => {
                if small {
                    let face = if ended {
                        Some(Reaction::Neutral)
                    } else {
                        Reaction::from_name(&name)
                    };
                    if let Some(face) = face.filter(|_| self.expanded) {
                        let reduced = self.motion.reduced;
                        self.scene.borrow_mut().panel.face.show(
                            face,
                            true,
                            None,
                            reduced,
                            Instant::now(),
                        );
                        self.kick();
                    }
                    return;
                }
                if self.held || self.expanded {
                    return;
                }
                if ended {
                    self.living.face = None;
                    // The reminder pill has the notch for its seconds.
                    if self.alerts.shown() {
                        return;
                    }
                    if self.living.hovering {
                        self.info_pill();
                    } else {
                        self.rest(true);
                    }
                } else if let Some(reaction) = Reaction::from_name(&name) {
                    if self.alerts.shown() {
                        return;
                    }
                    self.living.face = Some(rules::Face {
                        hover,
                        laughing: reaction == Reaction::Laughing,
                    });
                    self.react(reaction);
                }
            }
            Event::Sleepy { on } => {
                self.sleepy = on;
                let now = Instant::now();
                let mut scene = self.scene.borrow_mut();
                if !self.held
                    && !self.expanded
                    && scene.host.state() == IslandState::Mini
                    && !scene.host.is_animating()
                {
                    scene
                        .face
                        .show_mini(on, true, None, self.motion.reduced, now);
                    drop(scene);
                    self.kick();
                }
            }
            Event::Life { movement, small } => {
                let Some(movement) = LifeMove::from_name(&movement) else {
                    return;
                };
                if small && self.expanded {
                    let reduced = self.motion.reduced;
                    let moved = self.scene.borrow_mut().panel.face.play_life(
                        movement,
                        reduced,
                        Instant::now(),
                    );
                    if moved {
                        self.kick();
                    }
                }
                // The island's face moves only while the island stands still and shows it.
                let still = {
                    let scene = self.scene.borrow();
                    !scene.host.is_animating()
                        && matches!(
                            scene.host.state(),
                            IslandState::Mini | IslandState::Reaction
                        )
                };
                if !small && !self.held && !self.expanded && still {
                    let reduced = self.motion.reduced;
                    let moved =
                        self.scene
                            .borrow_mut()
                            .face
                            .play_life(movement, reduced, Instant::now());
                    if moved {
                        self.kick();
                    }
                }
            }
            Event::Exit { code } => self.exit(code),
            Event::Tray { force } => self.show_tray(force),
            Event::Notify { title, text } => self.balloon(&title, &text),
            Event::Window { action } => self.window_asked(&action),
            Event::Open => self.open_from_outside(),
            Event::OpenFolder { path } => {
                if OPENED.get() > 0 {
                    OPENED.set(OPENED.get() - 1);
                } else if let Err(error) = desktop::open_folder(std::path::Path::new(&path)) {
                    self.log(&format!("could not open the data folder: {error}"));
                }
            }
            Event::SettingsPage(page) => self.settings_page(*page),
            Event::OpenSettings { page } => self.open_settings(&page),
            _ => {}
        }
    }

    fn settings(&mut self, values: &std::collections::BTreeMap<String, String>) {
        let flag = |key: &str, default| {
            values
                .get(key)
                .map_or(default, |v| v.eq_ignore_ascii_case("true"))
        };
        let number = |key: &str| values.get(key).and_then(|v| v.parse::<f64>().ok());
        self.mascot = flag("MascotEnabled", true);
        let living = &mut self.living;
        living.notch_width = number("NotchWidth").unwrap_or(living.notch_width);
        living.peek_on_hover = flag("PeekOnHover", true);
        let whole = |key: &str| number(key).map(|n| n as i32);
        living.offsets = (
            whole("HorizontalOffset").unwrap_or(living.offsets.0),
            whole("TopMargin").unwrap_or(living.offsets.1),
        );
        living.always_show = flag("AlwaysShowNotch", true);
        living.click_outside = flag("CollapseOnClickOutside", true);
        living.auto_collapse_s = number("AutoCollapseSeconds").unwrap_or(0.0).max(0.0) as u32;
        self.alerts.enabled = flag("ReminderPillAlert", true);
        self.alerts.blink = flag("ReminderBlink", true);
        self.alerts.percent = number("ReminderAlertWidthPercent").unwrap_or(50.0) as i32;
        self.accent_windows = values.get("AccentSource").is_some_and(|v| v == "Windows");
        {
            let mut scene = self.scene.borrow_mut();
            if let Some(opacity) = number("PanelOpacity") {
                scene.host.set_panel_opacity(opacity);
            }
            scene.host.set_mascot_look(self.mascot);
            scene
                .panel
                .set_collapse_on_escape(flag("CollapseOnEscape", true));
            let drop_down = values.get("ListSwitcher").is_some_and(|v| v == "Dropdown");
            let theme = scene.theme;
            let compact = values.get("Density").is_some_and(|v| v == "Compact");
            scene
                .panel
                .set_look(self.mascot, drop_down, compact, &theme);
        }
        self.theme();
        if self.shown {
            self.tell_state();
        }
    }

    fn theme(&mut self) {
        let mut theme = if self.light {
            Theme::light()
        } else {
            Theme::dark()
        };
        if self.accent_windows
            && let Some([r, g, b]) = desktop::windows_accent()
        {
            theme = theme.with_accent(Color::from_rgb8(r, g, b));
        }
        self.scene.borrow_mut().theme = theme;
        if let Some(open) = &self.settings {
            open.window.set_theme(theme);
        }
        dialogs::set_context(self.settings_owner(), theme);
        self.redraw();
    }

    /// Asks the brain where the window goes and puts it there.
    fn place(&mut self) {
        let large = self.living.large;
        let reply: Option<Value> = self.bridge.query(&Question::Place {
            expanded: large,
            open_up: self.living.open_up,
            width: (self.window_width > HOST_WIDTH).then_some(self.window_width),
        });
        let Some(placement) = reply.as_ref().and_then(Placement::from_reply) else {
            return;
        };
        self.placement = Some(placement);
        {
            let mut scene = self.scene.borrow_mut();
            scene.scale = placement.scale as f32;
            let host = &mut scene.host;
            host.set_host_width(f64::from(placement.window.width) / placement.scale);
            host.set_host_height(f64::from(placement.window.height) / placement.scale);
            host.set_edge(placement.edge);
            host.set_bottom_anchored(placement.bottom_anchored);
            host.set_compact_centre(placement.compact_centre);
        }
        if let Err(error) = self.window.place(placement.window) {
            // It fails while the PC is locked or the display is off; the next event draws again.
            self.log(&format!("the island could not be drawn: {error}"));
        }
    }

    fn show_first(&mut self) {
        if self.shown {
            return;
        }
        self.shown = true;
        self.place();
        self.rest(false);
        self.apply_visibility();
        set_timer(self.main, PREWARM_TIMER, 1000);
    }

    /// Lays the panel out once while the island rests, so the first opening does not wait for new text.
    fn prewarm(&mut self) {
        kill_timer(self.main, PREWARM_TIMER);
        if !self.expanded && !self.scene.borrow().host.is_animating() {
            self.layout_panel();
        }
    }

    /// The panel's height on this monitor; lays it out.
    fn layout_panel(&mut self) -> f64 {
        let limit = if self.living.limit > 0.0 {
            self.living.limit.min(MAX_HEIGHT)
        } else {
            MAX_HEIGHT
        };
        let mut scene = self.scene.borrow_mut();
        let theme = scene.theme;
        scene.panel_height = scene.panel.layout(limit);
        // Scrolling a row into view moves things; lay out once more.
        if scene.panel.place_focus(&theme) {
            scene.panel_height = scene.panel.layout(limit);
        }
        f64::from(scene.panel_height)
    }

    /// After a change: a panel that is open takes its new height.
    fn fit_panel(&mut self) {
        if !self.expanded || self.scene.borrow().host.state() != IslandState::Panel {
            return;
        }
        let height = self.layout_panel();
        let changed = (height - self.scene.borrow().host.requested().1).abs() >= 0.5;
        if changed {
            {
                let now = Instant::now();
                let mut scene = self.scene.borrow_mut();
                let time = if scene.host.is_animating() {
                    self.motion.expand
                } else {
                    self.motion.normal
                };
                // Gone while the panel changes its height; it fades in again when that is over.
                scene
                    .host
                    .show_shadow(false, std::time::Duration::ZERO, now);
                scene.host.animate_to(
                    IslandState::Panel,
                    f64::from(PANEL_WIDTH),
                    height,
                    time,
                    Ease::Decelerate,
                    now,
                );
            }
            // Without animations it is there at once and no frame will say so.
            if !self.scene.borrow().host.is_animating() {
                self.panel_stands();
            }
            self.kick();
        }
    }

    /// Does what the panel asked for.
    fn panel_acts(&mut self) {
        let acts = std::mem::take(&mut self.scene.borrow_mut().acts);
        for act in acts {
            self.act(act);
        }
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Send(command) => self.send_text(command),
            Act::All(commands) => {
                for command in commands {
                    self.send_text(command);
                }
            }
            Act::Collapse => self.collapse(),
            Act::Exit => self.exit(0),
            // The panel closes first, so that it does not sit over the window.
            Act::Settings => {
                self.collapse();
                self.open_settings("");
            }
            Act::Menu(entries) => self.open_menu(&entries),
            Act::ListDropdown => self.open_list(),
            Act::EditMenu => self.open_edit_menu(),
            Act::Edit(command) => {
                let owner = Some(self.window.hwnd());
                let after = self.scene.borrow_mut().panel.edit(command, owner);
                if let Some(after) = after {
                    self.act(after);
                }
                self.redraw();
            }
            Act::Calendar(button, date) => self.open_calendar(button, date),
            Act::PickDay => {}
            Act::Animate => self.kick(),
            Act::DragRow(id) => {
                let ids = self
                    .bridge
                    .query(&Question::GroupIds { id })
                    .and_then(|a| serde_json::from_value::<Vec<i64>>(a.get("ids")?.clone()).ok())
                    .unwrap_or_default();
                self.scene.borrow_mut().panel.drag_group(ids);
                self.kick();
            }
            Act::RowMenu(row, target) => {
                let owner = Some(self.window.hwnd());
                let menu = self.scene.borrow_mut().panel.row_menu(row, target, owner);
                if let Some(menu) = menu {
                    self.open_context(menu);
                }
            }
            Act::RowEdit(row, target, command) => {
                let owner = Some(self.window.hwnd());
                let after = self
                    .scene
                    .borrow_mut()
                    .panel
                    .row_edit(row, target, command, owner);
                if let Some(after) = after {
                    self.act(after);
                }
                self.redraw();
            }
            // Turned into commands by the panel.
            Act::QuickTyped | Act::SearchTyped | Act::ListNameTyped | Act::QuickAdd => {}
        }
        self.drain();
    }

    /// A point of the window (DIPs) on the screen.
    fn screen(&self, x: f32, y: f32) -> (i32, i32) {
        let at = desktop::window_rect(self.window.hwnd());
        let scale = self.scene.borrow().scale;
        (
            at.left + (x * scale).round() as i32,
            at.top + (y * scale).round() as i32,
        )
    }

    fn open_popup(&mut self, spec: Spec) {
        let theme = self.scene.borrow().theme;
        match self.popups.open(spec, &theme) {
            Ok(_) => self.scene.borrow_mut().popup_open = true,
            Err(error) => self.log(&format!("a menu could not be opened: {error}")),
        }
    }

    fn open_menu(&mut self, entries: &[Option<crate::panel::acts::Entry>]) {
        let menu = self.scene.borrow_mut().panel.menu(entries);
        self.open_context(menu);
    }

    fn open_edit_menu(&mut self) {
        let owner = Some(self.window.hwnd());
        let menu = self.scene.borrow_mut().panel.edit_menu(owner);
        self.open_context(menu);
    }

    fn open_context(&mut self, menu: MenuList) {
        let (x, y) = desktop::pointer();
        self.open_popup(Spec {
            content: Box::new(menu),
            anchor: PixelRect::new(x, y, 0, 0),
            side: Side::Point,
            surface: Surface::MENU,
            kind: Kind::Menu,
            width: None,
        });
    }

    fn open_list(&mut self) {
        let (content, button, origin, scale) = {
            let mut scene = self.scene.borrow_mut();
            let height = scene.panel_height;
            let origin = scene.host.panel_origin(height);
            let (content, button) = scene.panel.list_menu();
            (content, button, origin, scene.scale)
        };
        let (left, top) = self.screen(button.left + origin.0, button.top + origin.1);
        let size = (
            (button.width() * scale).round() as i32,
            (button.height() * scale).round() as i32,
        );
        self.open_popup(Spec {
            content,
            anchor: PixelRect::new(left, top, size.0, size.1),
            side: Side::Below {
                gap: (4.0 * scale).round() as i32,
            },
            surface: Surface::LIST,
            kind: Kind::Menu,
            width: Some(button.width()),
        });
    }

    fn open_calendar(&mut self, button: ti_ui::graphics::Rect, date: Option<Date>) {
        let (content, origin, scale) = {
            let mut scene = self.scene.borrow_mut();
            let height = scene.panel_height;
            let origin = scene.host.panel_origin(height);
            (scene.panel.date_popup(date), origin, scene.scale)
        };
        let (left, top) = self.screen(button.left + origin.0, button.top + origin.1);
        let size = (
            (button.width() * scale).round() as i32,
            (button.height() * scale).round() as i32,
        );
        self.open_popup(Spec {
            content: Box::new(content),
            anchor: PixelRect::new(left, top, size.0, size.1),
            side: Side::Below {
                gap: (4.0 * scale).round() as i32,
            },
            surface: Surface::CARD,
            kind: Kind::Panel,
            width: None,
        });
    }

    fn popup_news(&mut self) {
        for event in self.popups.events() {
            if let PopupEvent::Clicked(action) = event {
                let act = self.scene.borrow().panel.act_of(action);
                let day = self
                    .popups
                    .with_content::<DatePopup, _>(|d| d.calendar.chosen());
                match act {
                    Some(Act::PickDay) => {
                        if let Some(date) = day.flatten() {
                            let date = format_day(date);
                            self.send(&Command::SetEditDate { date: Some(&date) });
                        }
                    }
                    Some(act) => self.act(act),
                    None => {}
                }
                // A date closes its pop-up.
                if day.is_some() {
                    self.popups.close();
                }
            }
        }
        if !self.popups.is_open() {
            // Read to the end: a finished menu would otherwise keep its window, and tooltips away.
            self.popups.close();
            self.scene.borrow_mut().popup_open = false;
        }
    }

    fn popup_key(&mut self, code: u32, character: bool) {
        if character {
            if let Some(c) = char::from_u32(code) {
                self.popups.char(c);
            }
        } else {
            self.popups.key(code);
        }
    }

    fn panel_tip(&mut self) {
        let (text, theme) = {
            let scene = self.scene.borrow();
            (scene.panel.tooltip().map(str::to_owned), scene.theme)
        };
        let Some(text) = text else {
            self.popups.hide_tooltip();
            return;
        };
        let (x, y) = desktop::pointer();
        if let Err(error) = self.popups.tooltip(&text, x, y, &theme) {
            self.log(&format!("a tooltip could not be shown: {error}"));
        }
    }

    /// Redraws, and runs the frame timer while something moves.
    fn kick(&mut self) {
        let moving = {
            let mut scene = self.scene.borrow_mut();
            let panel = scene.panel.needs_frames();
            panel
                || scene.host.needs_frames()
                || scene.face.needs_frames()
                || scene.anim.is_active()
        };
        // While hidden nothing moves and no picture is made.
        if moving && (self.living.visible || !self.shown) {
            frame_timer(self.main, true);
        } else {
            frame_timer(self.main, false);
        }
        self.redraw();
    }

    fn redraw(&self) {
        self.window.invalidate();
        if !self.scene.borrow().host.is_animating() {
            self.window.update_access();
        }
    }

    /// The open panel stands still: the usual window width again (it may have been opened from a wide reminder) and
    /// the soft shadow.
    pub(super) fn panel_stands(&mut self) {
        self.restore_width();
        let fast = self.motion.fast;
        self.scene
            .borrow_mut()
            .host
            .show_shadow(true, fast, Instant::now());
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let (finished, moving, island_moving, changed) = {
            let mut scene = self.scene.borrow_mut();
            let finished = scene.host.tick(now);
            scene.face.tick(now);
            scene.anim.tick(now);
            let slid = !scene.anim.take_changed().is_empty();
            let after = scene.panel.tick(now);
            if !after.is_empty() {
                scene.acts.extend(after);
                let _ = post_message(self.main, WM_PANEL_ACTS, WPARAM(0), LPARAM(0));
            }
            let panel = self.expanded && scene.panel.needs_frames();
            // Both are asked, so that neither keeps an old answer.
            let island = scene.host.take_changed() | scene.face.take_changed() | slid;
            (
                finished,
                panel
                    || scene.host.needs_frames()
                    || scene.face.needs_frames()
                    || scene.anim.is_active(),
                scene.host.is_animating(),
                // The last picture of a movement of the panel comes when it no longer needs frames.
                self.expanded || finished || island,
            )
        };
        if island_moving || finished {
            if self.frames.0 == 0 {
                self.frames.1 = now;
            }
            self.frames.0 += 1;
        }
        if changed {
            self.drawn += 1;
            let _ = self.window.redraw_now();
        }
        if finished {
            self.window.update_access();
            let (count, since) = std::mem::replace(&mut self.frames, (0, now));
            if crate::options::DEV {
                let ms = now.duration_since(since).as_millis();
                self.log(&format!("frames: {count} in {ms} ms"));
            }
            if self.expanded {
                self.panel_stands();
                self.kick();
                return;
            }
            if self.living.large {
                self.shrink();
            } else {
                self.alert_arrived();
                self.settled();
                self.check_pointer();
            }
        }
        if !moving {
            frame_timer(self.main, false);
        }
    }

    /// `RunDemo`: holds one state for pictures and measurements.
    fn demo(&mut self, demo: &str) {
        self.held = true;
        let lower = demo.to_ascii_lowercase();
        if let Some(count) = lower.strip_prefix("cycle:").and_then(|n| n.parse().ok()) {
            self.held = false;
            self.cycles_left = count;
            set_timer(self.main, CYCLE_TIMER, 4000);
        } else if let Some(reaction) = lower.strip_prefix("face:").and_then(Reaction::from_name) {
            self.react(reaction);
        } else if lower == "dialog" {
            self.held = false;
            DIALOG_DEMO.set(true);
            // So that a frame timer runs when the dialog comes; its loop would wait without one.
            self.react(Reaction::Happy);
            self.send(&Command::SettingsOpen);
            self.send(&Command::Reset);
        } else if lower == "info" {
            self.info_pill();
        } else if lower == "peek" {
            self.info_pill();
            self.living.hovering = true;
            self.start_peek();
        } else if lower == "edit" || lower == "calendar" {
            // C# also opens the date pop-up for "calendar"; --snap shows it in neither program, and it is not opened here.
            self.expand();
            self.then(|app| {
                let first = app.scene.borrow().panel.first_row();
                if let Some(id) = first {
                    app.send(&Command::BeginEdit { id });
                }
            });
        } else if lower == "newlist" || lower == "deletelist" {
            self.expand();
            self.then(if lower == "newlist" {
                |app| app.send(&Command::CardNewList)
            } else {
                |app| {
                    let list = app.scene.borrow().panel.first_list();
                    match list {
                        Some(id) => app.send(&Command::DeleteListCard { id }),
                        None => app.send(&Command::CardNewList),
                    }
                }
            });
        } else if lower == "panel" {
            self.expand();
            if let Some(text) = self.options.typed.clone() {
                self.send(&Command::NewTitle { text: &text });
            }
        } else {
            self.sleepy = lower == "sleepy";
            self.rest(false);
        }
    }

    fn cycle(&mut self) {
        set_timer(self.main, CYCLE_TIMER, 750);
        if !self.expanded {
            self.expand();
            return;
        }
        self.collapse();
        self.cycles_left = self.cycles_left.saturating_sub(1);
        if self.cycles_left == 0 {
            kill_timer(self.main, CYCLE_TIMER);
            self.log("cycles done");
        }
    }

    fn snap(&mut self) {
        kill_timer(self.main, SNAP_TIMER);
        let settings = self.options.snap_settings.clone();
        let Some(path) = settings.clone().or_else(|| self.options.snap.clone()) else {
            return;
        };
        let pixels = if settings.is_some() {
            self.settings.as_ref().and_then(|open| open.window.pixels())
        } else {
            let _ = self.window.redraw_now();
            self.window.pixels()
        };
        match pixels {
            Some((width, height, pixels)) => {
                if let Err(error) =
                    crate::snap::save(std::path::Path::new(&path), width, height, pixels)
                {
                    self.log(&format!("the picture could not be saved: {error}"));
                }
            }
            None => self.log("there is no picture to save"),
        }
        quit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_durations_follow_the_motion_policy() {
        assert_eq!(
            motion_of(false, true),
            Motion::from_millis(false, 120, 200, 260, 180)
        );
        assert_eq!(
            motion_of(true, true),
            Motion::from_millis(true, 0, 0, 120, 120)
        );
        assert_eq!(
            motion_of(true, false),
            Motion::from_millis(true, 0, 0, 0, 0)
        );
    }
}
