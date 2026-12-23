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
use ti_ui::anim::{Ease, FRAME_TIMER_MS, Motion};
use ti_ui::graphics::{Canvas, Color, Rect, Transform2D};
use ti_ui::theme::{ICON_FONTS, Theme};
use ti_ui::widget::WidgetId;
use ti_ui::window::{LayeredWindow, WindowContext, WindowHandler, WindowOptions};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, SetTimer, TranslateMessage, WM_DISPLAYCHANGE, WM_HOTKEY,
    WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMECHANGE, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{Error, PCWSTR, Result, w};

use crate::island::expressions::Reaction;
use crate::island::face::{FaceRig, LifeMove};
use crate::island::host::{COMPACT_SCALE, Content, HOST_WIDTH, IslandHost, IslandState};
use crate::island::info::{self, Info};
use crate::island::place::{self, Placement};
use crate::options::Options;

const WM_SESSION_CHANGE: u32 = 0x02B1;
const ANIM_TIMER: usize = 1;
const SNAP_TIMER: usize = 2;
const CYCLE_TIMER: usize = 3;
const PANEL_WIDTH: f64 = 420.0;
const PANEL_HEIGHT: f64 = 550.0;

/// What the island window shows.
struct Scene {
    host: IslandHost,
    face: FaceRig,
    info: Info,
    theme: Theme,
    icons: &'static str,
    /// What a screen reader calls the island.
    name: String,
    scale: f32,
}

impl Scene {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        let (face, info, theme, icons) = (&self.face, &self.info, &self.theme, self.icons);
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
                c.with_transform(place(info::SIZE.0, 0.0, parts), |c| {
                    info::draw(c, theme, info, icons, parts.info);
                });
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

struct View {
    scene: Rc<RefCell<Scene>>,
    main: HWND,
    id: WidgetId,
}

impl WindowHandler for View {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        if let Ok(mut scene) = self.scene.try_borrow_mut() {
            scene.paint(canvas);
        }
    }

    fn accessibility(&mut self) -> Option<Tree> {
        let scene = self.scene.try_borrow().ok()?;
        let island = scene.host.island_rect();
        let mut node = AccessNode::new(
            self.id,
            Role::Button,
            scene.name.clone(),
            Rect::new(island.left, island.top, island.right, island.bottom),
        );
        // The open panel is a place with things in it, not a button.
        if scene.host.state() == IslandState::Panel {
            node.role = Role::Group;
        }
        Some(Tree {
            name: "TaskIsland".into(),
            nodes: vec![node],
            scale: scene.scale,
        })
    }

    fn access_action(
        &mut self,
        _ctx: &WindowContext,
        id: WidgetId,
        action: Action,
        _value: Option<String>,
    ) {
        if id == self.id && action == Action::Click {
            // SAFETY: posting to our own window.
            let _ = unsafe { PostMessageW(Some(self.main), WM_ISLAND_CLICK, WPARAM(0), LPARAM(0)) };
        }
    }
}

struct App {
    bridge: Bridge,
    main: HWND,
    window: Rc<LayeredWindow>,
    scene: Rc<RefCell<Scene>>,
    options: Options,
    motion: Motion,
    mascot: bool,
    notch_width: f64,
    accent_windows: bool,
    light: bool,
    sleepy: bool,
    expanded: bool,
    /// A `--demo` holds the island: the brain's faces are left out.
    held: bool,
    placement: Option<Placement>,
    shown: bool,
    ready: bool,
    cycles_left: u32,
    frames: (u32, Instant),
}

thread_local! {
    /// A message about a failed start has been shown.
    static TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static BRIDGE: std::cell::Cell<Option<Bridge>> = const { std::cell::Cell::new(None) };
}

/// Does `f` with the program; skipped while it is busy (a dialog's own message loop), the events then wait.
fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|app| {
        if let Ok(mut app) = app.try_borrow_mut()
            && let Some(app) = app.as_mut()
        {
            f(app);
        }
    });
}

/// The dialogs of start-up and the reminder question. The other dialogs come with phase 6.
fn ask(question: Ask) -> Answer {
    match question {
        Ask::StartFailure { details } => {
            TOLD.set(true);
            crate::error_box(&format!("TaskIsland could not open its data.\n\n{details}"));
            Answer::Startup {
                choice: "exit".into(),
            }
        }
        Ask::Alert { .. } => Answer::Alert { shown: false },
        _ => Answer::Ok { ok: false },
    }
}

extern "system" fn main_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let bridge = BRIDGE.get();
    match msg {
        ti_bridge::WM_BRIDGE_WAKE => {
            if let Some(b) = bridge {
                b.pump();
                with_app(App::drain);
            }
        }
        WM_TIMER if w.0 == ti_bridge::BRIDGE_TIMER_ID => {
            if let Some(b) = bridge {
                b.pump();
                with_app(App::drain);
            }
        }
        WM_TIMER if w.0 == ANIM_TIMER => with_app(App::frame),
        WM_TIMER if w.0 == SNAP_TIMER => with_app(App::snap),
        WM_TIMER if w.0 == CYCLE_TIMER => with_app(App::cycle),
        WM_ISLAND_CLICK => with_app(App::click),
        WM_HOTKEY | WM_POWERBROADCAST | WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_SETTINGCHANGE
        | WM_SESSION_CHANGE => {
            if let Some(b) = bridge {
                b.message(hwnd, msg, w, l);
                with_app(App::drain);
            }
        }
        _ => {}
    }
    // SAFETY: the default handling of a window we made.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// The hidden window that owns the timers and the one Windows' notices are sent to. Both are top-level windows.
fn hidden_windows() -> Result<(HWND, HWND)> {
    // SAFETY: standard window class and window creation with static names.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("TaskIsland.Main");
        let registered = RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(main_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        });
        if registered == 0 {
            return Err(Error::from_thread());
        }
        let make = || {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        };
        Ok((make()?, make()?))
    }
}

/// The user's Windows accent colour (`Appearance.WindowsAccent`).
fn windows_accent() -> Option<Color> {
    let key = w!(r"Software\Microsoft\Windows\DWM");
    let read = |name: PCWSTR| {
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: `value` has room for the four bytes asked for.
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&raw mut size),
            )
        };
        result.is_ok().then_some(value.to_le_bytes())
    };
    if let Some([r, g, b, _]) = read(w!("AccentColor")) {
        return Some(Color::from_rgb8(r, g, b));
    }
    read(w!("ColorizationColor")).map(|[b, g, r, _]| Color::from_rgb8(r, g, b))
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
    let (main, notice) = hidden_windows()?;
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
    let (bridge, start) = Bridge::start(main, &wanted, ask)?;
    BRIDGE.set(Some(bridge));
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
        face: FaceRig::new(),
        info: Info::default(),
        theme: Theme::dark(),
        icons: ti_ui::text::installed_font(&ICON_FONTS),
        name: "TaskIsland".into(),
        scale: 1.0,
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
        },
    )?);
    window.enable_access();
    place::apply_island_styles(window.hwnd());

    let app = App {
        bridge,
        main,
        window,
        scene,
        options,
        motion: Motion::default(),
        mascot: true,
        notch_width: 0.0,
        accent_windows: false,
        light: false,
        sleepy: false,
        expanded: false,
        held: false,
        placement: None,
        shown: false,
        ready: false,
        cycles_left: 0,
        frames: (0, Instant::now()),
    };
    APP.set(Some(app));
    if let Some(delay) = APP.with_borrow(|a| {
        a.as_ref().and_then(|a| {
            a.options
                .snap
                .as_ref()
                .map(|_| a.options.snap_delay_ms.unwrap_or(2200))
        })
    }) {
        // SAFETY: a timer on our own window.
        unsafe { SetTimer(Some(main), SNAP_TIMER, delay, None) };
    }
    with_app(App::drain);

    let mut message = MSG::default();
    // SAFETY: an ordinary message loop on the UI thread.
    let code = unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        message.wParam.0 as i32
    };
    std::mem::forget(APP.take());
    Ok(code)
}

impl App {
    fn log(&self, text: &str) {
        self.bridge.send(&Command::Log { text });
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
            if let Some(demo) = self.options.demo.clone() {
                self.demo(&demo);
            }
        }
    }

    fn on(&mut self, event: Event) {
        match event {
            Event::Ready => self.ready = true,
            Event::Panel(panel) => {
                let pill = panel.pill;
                {
                    let mut scene = self.scene.borrow_mut();
                    scene.info = Info {
                        text: pill.text,
                        fraction: pill.fraction,
                        has_overdue: pill.has_overdue,
                    };
                    if !self.expanded && scene.host.state() != IslandState::Reaction {
                        scene.name = format!("TaskIsland: {}", scene.info.text);
                    }
                }
                self.redraw();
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
            Event::Face { name, small, ended } => {
                // A small face is the one on the panel (phase 3).
                if small || self.held || self.expanded {
                    return;
                }
                if ended {
                    self.rest(true);
                } else if let Some(reaction) = Reaction::from_name(&name) {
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
                if !small && !self.held && !self.expanded {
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
            // SAFETY: ends the message loop.
            Event::Exit { code } => unsafe { PostQuitMessage(code) },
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
        self.notch_width = number("NotchWidth").unwrap_or(self.notch_width);
        self.accent_windows = values.get("AccentSource").is_some_and(|v| v == "Windows");
        {
            let mut scene = self.scene.borrow_mut();
            if let Some(opacity) = number("PanelOpacity") {
                scene.host.set_panel_opacity(opacity);
            }
            scene.host.set_mascot_look(self.mascot);
        }
        self.theme();
    }

    fn theme(&mut self) {
        let mut theme = if self.light {
            Theme::light()
        } else {
            Theme::dark()
        };
        if self.accent_windows
            && let Some(accent) = windows_accent()
        {
            theme = theme.with_accent(accent);
        }
        self.scene.borrow_mut().theme = theme;
        self.redraw();
    }

    /// Asks the brain where the window goes and puts it there.
    fn place(&mut self) {
        let reply: Option<Value> = self.bridge.query(&Question::Place {
            expanded: self.expanded,
            open_up: false,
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
        self.window.show_no_activate();
        place::reassert_topmost(self.window.hwnd());
    }

    /// `AnimateToRest`: the small face, or the count when the mascot is off.
    fn rest(&mut self, animate: bool) {
        let d = if animate {
            self.motion.collapse
        } else {
            std::time::Duration::ZERO
        };
        let now = Instant::now();
        {
            let mut scene = self.scene.borrow_mut();
            scene.name = format!("TaskIsland: {}", scene.info.text);
            let (state, w, h) = if self.mascot {
                scene
                    .face
                    .show_mini(self.sleepy, animate, Some(d), self.motion.reduced, now);
                (IslandState::Mini, 120.0, 32.0)
            } else {
                (IslandState::Info, self.notch_width, 36.0)
            };
            scene.host.animate_to(state, w, h, d, Ease::Accelerate, now);
        }
        self.kick();
    }

    fn react(&mut self, reaction: Reaction) {
        let now = Instant::now();
        {
            let mut scene = self.scene.borrow_mut();
            let from_mini = scene.host.state() == IslandState::Mini;
            scene.name = reaction.describe().into();
            if scene.host.state() != IslandState::Reaction {
                scene.host.animate_to(
                    IslandState::Reaction,
                    232.0,
                    56.0,
                    self.motion.expand,
                    Ease::Decelerate,
                    now,
                );
            }
            let arrive = from_mini.then_some(self.motion.expand);
            scene
                .face
                .show(reaction, true, arrive, self.motion.reduced, now);
        }
        self.kick();
    }

    fn info_pill(&mut self) {
        let width = self.notch_width;
        {
            let mut scene = self.scene.borrow_mut();
            scene.name = format!("TaskIsland: {}", scene.info.text);
        }
        self.scene.borrow_mut().host.animate_to(
            IslandState::Info,
            width,
            36.0,
            self.motion.expand,
            Ease::Decelerate,
            Instant::now(),
        );
        self.kick();
    }

    /// Opens the (still empty) panel: the window grows first, then the island.
    fn expand(&mut self) {
        self.expanded = true;
        self.scene.borrow_mut().name = "TaskIsland: to-do panel".into();
        place::set_no_activate(self.window.hwnd(), false);
        self.place();
        self.scene.borrow_mut().host.animate_to(
            IslandState::Panel,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            self.motion.expand,
            Ease::Decelerate,
            Instant::now(),
        );
        self.kick();
    }

    fn collapse(&mut self) {
        self.scene
            .borrow_mut()
            .host
            .show_shadow(false, std::time::Duration::ZERO, Instant::now());
        self.expanded = false;
        self.rest(true);
        if !self.scene.borrow().host.is_animating() {
            self.shrink();
        }
    }

    /// A click on the resting island (the mouse comes with phase 5).
    fn click(&mut self) {
        if !self.expanded {
            self.expand();
        }
    }

    /// The window gets small again once the panel is gone.
    fn shrink(&mut self) {
        place::set_no_activate(self.window.hwnd(), true);
        self.place();
    }

    /// Redraws, and runs the frame timer while something moves.
    fn kick(&mut self) {
        let moving = {
            let scene = self.scene.borrow();
            scene.host.needs_frames() || scene.face.needs_frames()
        };
        // SAFETY: a timer on our own window.
        unsafe {
            if moving {
                SetTimer(Some(self.main), ANIM_TIMER, FRAME_TIMER_MS, None);
            } else {
                let _ = KillTimer(Some(self.main), ANIM_TIMER);
            }
        }
        self.redraw();
    }

    fn redraw(&self) {
        self.window.invalidate();
        if !self.scene.borrow().host.is_animating() {
            self.window.update_access();
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let (finished, moving, island_moving) = {
            let mut scene = self.scene.borrow_mut();
            let finished = scene.host.tick(now);
            scene.face.tick(now);
            (
                finished,
                scene.host.needs_frames() || scene.face.needs_frames(),
                scene.host.is_animating(),
            )
        };
        if island_moving || finished {
            if self.frames.0 == 0 {
                self.frames.1 = now;
            }
            self.frames.0 += 1;
        }
        let _ = self.window.redraw_now();
        if finished {
            self.window.update_access();
            let (count, since) = std::mem::replace(&mut self.frames, (0, now));
            if crate::options::DEV {
                let ms = now.duration_since(since).as_millis();
                self.log(&format!("frames: {count} in {ms} ms"));
            }
            if self.expanded {
                let normal = self.motion.normal;
                self.scene.borrow_mut().host.show_shadow(true, normal, now);
                self.kick();
                return;
            }
            if self
                .placement
                .is_some_and(|p| f64::from(p.window.height) / p.scale > 64.5)
            {
                self.shrink();
            }
        }
        if !moving {
            // SAFETY: our own timer.
            let _ = unsafe { KillTimer(Some(self.main), ANIM_TIMER) };
        }
    }

    /// `RunDemo`: holds one state for pictures and measurements.
    fn demo(&mut self, demo: &str) {
        self.held = true;
        let lower = demo.to_ascii_lowercase();
        if let Some(count) = lower.strip_prefix("cycle:").and_then(|n| n.parse().ok()) {
            self.held = false;
            self.cycles_left = count;
            // SAFETY: a timer on our own window.
            unsafe { SetTimer(Some(self.main), CYCLE_TIMER, 4000, None) };
        } else if let Some(reaction) = lower.strip_prefix("face:").and_then(Reaction::from_name) {
            self.react(reaction);
        } else if lower == "info" || lower == "peek" {
            self.info_pill();
        } else if lower == "panel" {
            self.expand();
        } else {
            self.sleepy = lower == "sleepy";
            self.rest(false);
        }
    }

    fn cycle(&mut self) {
        // SAFETY: the same timer, from now on every 750 ms.
        unsafe { SetTimer(Some(self.main), CYCLE_TIMER, 750, None) };
        if !self.expanded {
            self.expand();
            return;
        }
        self.collapse();
        self.cycles_left = self.cycles_left.saturating_sub(1);
        if self.cycles_left == 0 {
            // SAFETY: our own timer.
            let _ = unsafe { KillTimer(Some(self.main), CYCLE_TIMER) };
            self.log("cycles done");
        }
    }

    fn snap(&mut self) {
        // SAFETY: our own timer, and then the end of the message loop.
        let _ = unsafe { KillTimer(Some(self.main), SNAP_TIMER) };
        let Some(path) = self.options.snap.clone() else {
            return;
        };
        let _ = self.window.redraw_now();
        match self.window.pixels() {
            Some((width, height, pixels)) => {
                if let Err(error) =
                    crate::snap::save(std::path::Path::new(&path), width, height, pixels)
                {
                    self.log(&format!("the picture could not be saved: {error}"));
                }
            }
            None => self.log("there is no picture to save"),
        }
        // SAFETY: ends the message loop.
        unsafe { PostQuitMessage(0) };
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
