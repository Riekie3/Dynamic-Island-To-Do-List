//! `IslandWindow.xaml.cs`: the island's states. Hover, peek, click, the sliver, opening and closing, and whether the
//! window is shown at all.

use std::time::{Duration, Instant};

use ti_bridge::{Command, FocusBar, Question};
use ti_ui::anim::Ease;
use ti_win::desktop;
use ti_win::message_window::{kill_timer, post_message, set_timer};
use windows::Win32::Foundation::{LPARAM, WPARAM};

use super::rules::{self, Do, Facts};
use super::{ALERT_TIMER, App, COLLAPSE_TIMER, PEEK_TIMER, PREWARM_TIMER, TUCK_TIMER};
use crate::island::expressions::Reaction;
use crate::island::host::{IslandEdge, IslandState};
use crate::island::place;

/// The part of a tucked notch that stays on the screen.
const SLIVER: f32 = 6.0;
const TUCK_AFTER_MS: u32 = 500;

pub const TUCK_X: u32 = 1;
pub const TUCK_Y: u32 = 2;
pub const PEEK_IN: u32 = 3;
pub const COUNT_OUT: u32 = 4;
pub const NUDGE: u32 = 5;
pub const SLIDE: u32 = 6;
pub const SLIDE_ALPHA: u32 = 7;

/// What the window knows about itself.
#[derive(Default)]
pub struct Living {
    pub hovering: bool,
    pub peeking: bool,
    pub tucked: bool,
    tuck_waiting: bool,
    pub user_hidden: bool,
    pub paused: bool,
    pub full_screen: bool,
    pub visible: bool,
    /// The face on the island, for what a click does.
    pub face: Option<rules::Face>,
    pub always_show: bool,
    pub peek_on_hover: bool,
    pub click_outside: bool,
    pub auto_collapse_s: u32,
    pub notch_width: f64,
    /// The saved place (`HorizontalOffset`, `TopMargin`).
    pub offsets: (i32, i32),
    /// When the panel last closed by itself because the user clicked elsewhere.
    pub closed_outside: Option<Instant>,
    /// The window has the size of the open panel.
    pub large: bool,
    pub open_up: bool,
    /// The tallest the panel may be where it opens (DIPs); 0 before the first opening.
    pub limit: f32,
    /// The running focus session.
    pub focus: Option<FocusBar>,
    /// A test holds the pointer on the island: the real mouse is not asked.
    pub pinned_pointer: bool,
    /// The top task and its list colour, for the peek.
    pub top: Option<(String, String)>,
    /// The window state last told to the brain.
    told: Option<[bool; 5]>,
}

impl App {
    pub(super) fn facts(&self) -> Facts {
        let scene = self.scene.borrow();
        Facts {
            expanded: self.expanded,
            hovering: self.living.hovering,
            alert: self.alerts.shown(),
            alert_held: self.alerts.held,
            focus: self.living.focus.is_some(),
            mascot: self.mascot,
            state: scene.host.state(),
            animating: scene.host.is_animating(),
            face: self.living.face,
            always_show: self.living.always_show,
            peek_on_hover: self.living.peek_on_hover,
            peeking: self.living.peeking,
        }
    }

    pub(super) fn mouse_entered(&mut self) {
        if self.expanded {
            return;
        }
        self.living.hovering = true;
        self.send(&Command::Efficiency { on: false });
        self.send(&Command::Interaction);
        for todo in rules::enter(self.facts()) {
            self.run(todo);
        }
    }

    pub(super) fn mouse_left(&mut self) {
        if self.expanded {
            return;
        }
        let facts = self.facts();
        self.living.hovering = false;
        for todo in rules::leave(Facts {
            hovering: false,
            ..facts
        }) {
            self.run(todo);
        }
    }

    /// A click on the resting island, or a screen reader pressing it.
    pub(super) fn click(&mut self) {
        if self.expanded {
            return;
        }
        self.send(&Command::Interaction);
        let todo = rules::click(self.facts());
        self.run(todo);
    }

    fn run(&mut self, todo: Do) {
        match todo {
            Do::Reveal => self.slide_to(false),
            Do::StopTuckTimer => self.stop_tuck_timer(),
            Do::StartTuckTimer => self.start_tuck_timer(),
            Do::StopPeekTimer => kill_timer(self.main, PEEK_TIMER),
            Do::PeekAfter(ms) => set_timer(self.main, PEEK_TIMER, ms),
            Do::HoverFace => self.send(&Command::Hover),
            Do::FocusHover => self.info_pill(),
            Do::Lift(on) => {
                {
                    let mut scene = self.scene.borrow_mut();
                    scene.host.set_hover(on);
                    let fast = self.motion.fast;
                    let to = if on { 2.0 } else { 0.0 };
                    scene
                        .anim
                        .to(NUDGE, to, fast, Ease::Decelerate, Instant::now());
                }
                self.kick();
            }
            Do::Rest => self.rest(true),
            Do::Rested => self.settled(),
            Do::EndAlert => self.end_alert(true),
            Do::OpenOnAlertList => {
                let list = self.alerts.list();
                self.end_alert(false);
                self.send(&Command::ShowList { id: list });
                self.expand();
            }
            Do::Laugh => self.send(&Command::RequestFace { name: "Laughing" }),
            Do::Open => self.expand(),
        }
    }

    /// The wider pill of the classic look, or of a hover.
    pub(super) fn info_pill(&mut self) {
        self.end_peek();
        // Under the mouse the focus pill shows its buttons; never the count or the peek.
        if let Some((w, h)) = self.focus_layout(true) {
            let name = self.resting_name();
            {
                let mut scene = self.scene.borrow_mut();
                scene.name = name;
                scene.host.animate_to(
                    IslandState::Info,
                    w,
                    h,
                    self.motion.expand,
                    Ease::Decelerate,
                    Instant::now(),
                );
            }
            self.kick();
            return;
        }
        let width = self.living.notch_width;
        {
            let mut scene = self.scene.borrow_mut();
            scene.name = format!("TaskIsland: {}", scene.info.text);
            scene.host.animate_to(
                IslandState::Info,
                width,
                36.0,
                self.motion.expand,
                Ease::Decelerate,
                Instant::now(),
            );
        }
        if self.living.peek_on_hover && self.living.hovering {
            set_timer(self.main, PEEK_TIMER, rules::INFO_PEEK_MS);
        }
        self.kick();
    }

    /// `StartPeek`: the pill widens and crossfades to the top task's title.
    pub(super) fn start_peek(&mut self) {
        kill_timer(self.main, PEEK_TIMER);
        // Never over a reminder pill: both draw their words in the same place.
        if self.expanded
            || self.alerts.shown()
            || self.living.focus.is_some()
            || !self.living.hovering
        {
            return;
        }
        let Some((title, colour)) = self.living.top.clone() else {
            return;
        };
        let now = Instant::now();
        let fast = self.motion.fast.as_secs_f64() * 1000.0;
        {
            let mut scene = self.scene.borrow_mut();
            if scene.host.state() != IslandState::Info {
                return;
            }
            let width = (self.living.notch_width + 140.0).min(360.0);
            scene.host.animate_to(
                IslandState::Info,
                width,
                36.0,
                self.motion.normal,
                Ease::Decelerate,
                now,
            );
            scene.name = format!("TaskIsland: next task {title}");
            scene.peek = Some((title, colour));
            scene
                .anim
                .to(COUNT_OUT, 1.0, self.motion.fast, Ease::Decelerate, now);
            let frames = [(0.0, 0.0), (fast / 2.0, 0.0), (fast * 1.5, 1.0)];
            scene.anim.keys(PEEK_IN, &frames, Ease::Decelerate, now);
        }
        self.living.peeking = true;
        self.kick();
    }

    pub(super) fn end_peek(&mut self) {
        self.living.peeking = false;
        let mut scene = self.scene.borrow_mut();
        scene.anim.stop(COUNT_OUT, 0.0);
        scene.anim.stop(PEEK_IN, 0.0);
        scene.peek = None;
    }

    // ---- AlwaysShowNotch off: the sliver ----

    pub(super) fn stop_tuck_timer(&mut self) {
        self.living.tuck_waiting = false;
        kill_timer(self.main, TUCK_TIMER);
    }

    pub(super) fn start_tuck_timer(&mut self) {
        self.living.tuck_waiting = true;
        set_timer(self.main, TUCK_TIMER, TUCK_AFTER_MS);
    }

    pub(super) fn tuck_due(&mut self) {
        self.stop_tuck_timer();
        if rules::wants_tuck(self.facts()) {
            self.slide_to(true);
        }
    }

    pub(super) fn slide_to(&mut self, tucked: bool) {
        if self.living.tucked == tucked {
            return;
        }
        self.living.tucked = tucked;
        let now = Instant::now();
        {
            let mut scene = self.scene.borrow_mut();
            // Towards the edge the island lies against; a floating pill slides up.
            let (mut x, mut y) = (0.0, 0.0);
            if tucked {
                let r = scene.host.island_rect();
                let dx = (r.right - r.left - SLIVER).max(0.0);
                let dy = (r.bottom - r.top - SLIVER).max(0.0);
                match self.placement.map_or(IslandEdge::Top, |p| p.edge) {
                    IslandEdge::Bottom => y = dy,
                    IslandEdge::Left => x = -dx,
                    IslandEdge::Right => x = dx,
                    _ => y = -dy,
                }
            }
            let d = if self.motion.reduced {
                Duration::ZERO
            } else {
                Duration::from_millis(160)
            };
            let ease = if tucked {
                Ease::Accelerate
            } else {
                Ease::Decelerate
            };
            scene.anim.to(TUCK_X, f64::from(x), d, ease, now);
            scene.anim.to(TUCK_Y, f64::from(y), d, ease, now);
        }
        self.log(if tucked {
            "notch tucked to a sliver"
        } else {
            "notch revealed"
        });
        self.kick();
    }

    /// After anything that changes what is on screen.
    pub(super) fn refresh_tuck(&mut self) {
        if self.living.always_show {
            self.stop_tuck_timer();
            self.slide_to(false);
        } else if rules::wants_tuck(self.facts()) {
            if !self.living.tucked && !self.living.tuck_waiting {
                self.start_tuck_timer();
            }
        } else {
            self.stop_tuck_timer();
            self.slide_to(false);
        }
    }

    /// `ApplyAlwaysShow`: the setting changed.
    pub(super) fn apply_always_show(&mut self) {
        if !self.living.always_show && !self.expanded && !self.living.hovering {
            self.start_tuck_timer();
        } else {
            self.refresh_tuck();
        }
    }

    // ---- resting ----

    /// `Rested`: a move to rest has ended.
    pub(super) fn settled(&mut self) {
        if self.expanded {
            return;
        }
        self.restore_width();
        self.refresh_tuck();
        if !self.living.hovering {
            self.send(&Command::Efficiency { on: true });
        }
    }

    /// The pointer is on the island or has left it while the island moved: Windows says nothing then.
    pub(super) fn check_pointer(&mut self) {
        // A demo holds the island as it is, wherever the pointer happens to be.
        if self.expanded || !self.living.visible || self.held || self.living.pinned_pointer {
            return;
        }
        let inside = self.pointer_on_island();
        if inside == self.living.hovering {
            return;
        }
        self.scene.borrow_mut().inside = inside;
        if inside {
            self.mouse_entered();
        } else {
            self.mouse_left();
        }
    }

    fn pointer_on_island(&self) -> bool {
        let at = desktop::window_rect(self.window.hwnd());
        let (px, py) = desktop::pointer();
        let scene = self.scene.borrow();
        let scale = scene.scale;
        scene.on_island((px - at.left) as f32 / scale, (py - at.top) as f32 / scale)
    }

    // ---- auto-collapse ----

    pub(super) fn start_auto_collapse(&mut self) {
        kill_timer(self.main, COLLAPSE_TIMER);
        if self.living.auto_collapse_s > 0 && self.options.demo.is_none() {
            set_timer(
                self.main,
                COLLAPSE_TIMER,
                self.living.auto_collapse_s.saturating_mul(1000),
            );
        }
    }

    /// Closes only when the mouse is away and nobody is typing or editing; otherwise waits another full period.
    pub(super) fn auto_collapse_due(&mut self) {
        if !self.expanded || self.living.auto_collapse_s == 0 {
            kill_timer(self.main, COLLAPSE_TIMER);
            return;
        }
        let busy = self.pointer_on_island() || {
            let mut scene = self.scene.borrow_mut();
            scene.popup_open || scene.panel.busy()
        };
        if !busy {
            self.log(&format!(
                "auto-collapse after {} s",
                self.living.auto_collapse_s
            ));
            self.collapse();
        }
    }

    /// The user clicked outside the open panel.
    pub(super) fn deactivated(&mut self) {
        // A pop-up is a window of its own: opening it is not a click outside.
        if self.expanded
            && self.living.click_outside
            && self.options.demo.is_none()
            && !self.scene.borrow().popup_open
            && desktop::foreground() != self.window.hwnd()
        {
            self.living.closed_outside = Some(Instant::now());
            self.collapse();
        }
    }

    // ---- visibility ----

    /// Shown while the panel is open or when nothing hides the notch.
    pub(super) fn apply_visibility(&mut self) {
        let l = &self.living;
        let show = self.expanded || !(l.user_hidden || l.paused || l.full_screen);
        if show && !self.living.visible {
            self.show_window();
            self.kick();
        } else if !show && self.living.visible {
            self.living.visible = false;
            self.window.hide();
            // Hidden under the mouse, the island is left, as WPF does. A reminder pill stays: its seconds run on.
            if self.living.hovering {
                self.scene.borrow_mut().inside = false;
                self.mouse_left();
            }
            self.send(&Command::Suppress {
                reason: "Hidden",
                on: true,
            });
            self.kick();
        }
        self.tell_state();
    }

    /// Puts the hidden island on the screen; the brain is told that faces can be seen again.
    fn show_window(&mut self) {
        self.living.visible = true;
        self.window.show_no_activate();
        desktop::reassert_topmost(self.window.hwnd());
        self.send(&Command::Suppress {
            reason: "Hidden",
            on: false,
        });
    }

    /// `SetFullScreen`: a full-screen program on the island's monitor has started or ended.
    fn set_full_screen(&mut self, on: bool) {
        if self.living.full_screen == on {
            return;
        }
        self.living.full_screen = on;
        self.send(&Command::Suppress {
            reason: "FullScreen",
            on,
        });
        self.log(if on {
            "full-screen app: notch hidden"
        } else {
            "full-screen ended: notch back"
        });
        // Something that happens by itself may show an island the user had hidden.
        if !on && !self.living.paused {
            self.living.user_hidden = false;
        }
        self.apply_visibility();
    }

    /// The brain is told what the window is like whenever that changes.
    pub(super) fn tell_state(&mut self) {
        let l = &self.living;
        let now = [
            l.visible,
            l.paused,
            l.user_hidden,
            l.full_screen,
            self.expanded,
        ];
        super::CAN_PILL.set(
            self.alerts.enabled
                && l.visible
                && !self.expanded
                && !(l.paused || l.user_hidden || l.full_screen),
        );
        if self.living.told == Some(now) {
            return;
        }
        self.living.told = Some(now);
        self.update_tray();
        self.send(&Command::WindowState {
            visible: now[0],
            paused: now[1],
            hidden: now[2],
            full_screen: now[3],
            expanded: now[4],
        });
    }

    /// What the brain asks of the window (`Compat.cs`: `Do`).
    pub(super) fn window_asked(&mut self, what: &str) {
        match what {
            "pause" => {
                self.living.paused = true;
                self.apply_visibility();
            }
            "resume" => {
                self.living.paused = false;
                self.living.user_hidden = false;
                self.apply_visibility();
            }
            // The island itself in front says nothing about the program behind it: what was stays (`IsOwn`).
            "full_screen_off" if desktop::foreground() == self.window.hwnd() => {}
            "full_screen_on" | "full_screen_off" => self.set_full_screen(what == "full_screen_on"),
            "auto_show" => {
                if !self.living.paused {
                    self.living.user_hidden = false;
                    self.apply_visibility();
                }
            }
            "toggle" => {
                if self.expanded {
                    self.collapse();
                } else {
                    self.open_from_outside();
                }
            }
            "collapse" => self.collapse(),
            "reposition" => self.reposition(),
            "styles" => {
                let hwnd = self.window.hwnd();
                place::apply_island_styles(hwnd);
                if self.expanded {
                    place::set_no_activate(hwnd, false);
                }
                desktop::reassert_topmost(hwnd);
            }
            "look" => {
                if self.expanded {
                    self.start_auto_collapse();
                } else {
                    self.rest(false);
                }
            }
            "always_show" => self.apply_always_show(),
            "pulse" => self.pulse_reminder(),
            _ => {}
        }
    }

    /// After a change of display, DPI or wake: the open panel may have moved to another monitor.
    fn reposition(&mut self) {
        if self.living.large {
            let way = self.bridge.query(&Question::Opening {
                height: f64::from(crate::panel::MAX_HEIGHT),
            });
            self.living.open_up = way.is_some_and(|w| w["open_up"] == true);
        }
        self.place();
    }

    /// A ring pulses twice around the island (not with reduced motion: the overdue dot shows).
    pub(super) fn pulse_reminder(&mut self) {
        if self.expanded || !self.living.visible || self.motion.reduced {
            return;
        }
        self.log("reminder pulse on the island");
        self.scene
            .borrow_mut()
            .host
            .pulse(Duration::from_millis(600), 2, Instant::now());
        self.kick();
    }

    /// Tray Open, the hotkey and a second launch.
    pub(super) fn open_from_outside(&mut self) {
        if !self.living.visible {
            self.show_window();
        }
        if self.expanded {
            desktop::bring_to_foreground(self.window.hwnd());
            let mut scene = self.scene.borrow_mut();
            let theme = scene.theme;
            scene.panel.focus_quick_add(&theme);
            drop(scene);
            self.redraw();
            return;
        }
        self.expand();
    }

    // ---- open and close ----

    /// The brain is told first: what it has to say (a question, a note, a bar that is out of date) is then in the panel
    /// from its first picture on.
    pub(super) fn expand(&mut self) {
        if self.expanded {
            return;
        }
        self.end_alert(false);
        self.send(&Command::Efficiency { on: false });
        self.send(&Command::PanelOpened);
        self.expanded = true;
        self.scene.borrow_mut().expanded = true;
        kill_timer(self.main, PEEK_TIMER);
        kill_timer(self.main, ALERT_TIMER);
        self.stop_tuck_timer();
        self.slide_to(false);
        self.end_peek();
        self.start_auto_collapse();
        self.send(&Command::FaceEnd);
        self.living.face = None;
        self.send(&Command::Suppress {
            reason: "PanelOpen",
            on: true,
        });
        self.tell_state();
        self.then(Self::open_panel);
    }

    fn open_panel(&mut self) {
        if !self.expanded {
            return;
        }
        kill_timer(self.main, PREWARM_TIMER);
        self.scene.borrow_mut().name = "TaskIsland: to-do panel".into();
        let way = self.bridge.query(&Question::Opening {
            height: f64::from(crate::panel::MAX_HEIGHT),
        });
        self.living.large = true;
        self.living.open_up = way.as_ref().is_some_and(|w| w["open_up"] == true);
        self.living.limit = way
            .and_then(|w| w["limit"].as_f64())
            .map_or(crate::panel::MAX_HEIGHT, |v| v as f32);
        // Grow first, while nothing moves.
        self.place();
        place::set_no_activate(self.window.hwnd(), false);
        desktop::bring_to_foreground(self.window.hwnd());
        self.scene.borrow_mut().panel.set_motion(
            self.motion.reduced,
            self.motion.fast,
            self.motion.normal,
        );
        let height = self.layout_panel();
        self.log(&format!(
            "panel opened {height:.1} DIP (limit {:.1}, {})",
            self.living.limit,
            if self.living.open_up { "up" } else { "down" }
        ));
        {
            let mut scene = self.scene.borrow_mut();
            scene.host.animate_to(
                IslandState::Panel,
                f64::from(crate::panel::WIDTH),
                height,
                self.motion.expand,
                Ease::Decelerate,
                Instant::now(),
            );
            let theme = scene.theme;
            scene.panel.focus_quick_add(&theme);
        }
        // Without animations it is open at once and no frame will say so.
        if !self.scene.borrow().host.is_animating() {
            self.panel_stands();
        }
        self.kick();
    }

    pub(super) fn collapse(&mut self) {
        if !self.expanded {
            return;
        }
        self.scene
            .borrow_mut()
            .host
            .show_shadow(false, Duration::ZERO, Instant::now());
        self.expanded = false;
        kill_timer(self.main, COLLAPSE_TIMER);
        {
            let mut scene = self.scene.borrow_mut();
            scene.expanded = false;
            scene.inside = false;
            scene.panel.cancel_drag();
        }
        self.living.hovering = false;
        self.window.release_mouse();
        let left = self.scene.borrow_mut().panel.finish_leaving();
        if !left.is_empty() {
            self.scene.borrow_mut().acts.extend(left);
            let _ = post_message(self.main, super::WM_PANEL_ACTS, WPARAM(0), LPARAM(0));
        }
        self.popups.close();
        self.popups.hide_tooltip();
        self.scene.borrow_mut().popup_open = false;
        // An open edit form or dialog card is dropped, not saved; the search words are forgotten.
        self.send(&Command::CancelTransient);
        self.send(&Command::EndSearch);
        self.tell_state();
        // The face is simply there again (`faceAnimate: false`).
        self.rest_with(true, false);
        if !self.scene.borrow().host.is_animating() {
            self.shrink();
        }
    }

    /// The window gets small again once the panel is gone.
    pub(super) fn shrink(&mut self) {
        if self.expanded || !self.living.large {
            return;
        }
        self.living.large = false;
        self.living.open_up = false;
        self.place();
        place::set_no_activate(self.window.hwnd(), true);
        self.send(&Command::Suppress {
            reason: "PanelOpen",
            on: false,
        });
        self.apply_visibility(); // hidden again if Hide, Pause or a full-screen program still holds
        self.settled();
        self.check_pointer();
    }

    /// `AnimateToRest`: the small face, or the count when the mascot is off.
    pub(super) fn rest(&mut self, animate: bool) {
        self.rest_with(animate, animate);
    }

    fn rest_with(&mut self, animate: bool, face_animate: bool) {
        let d = if animate {
            self.motion.collapse
        } else {
            Duration::ZERO
        };
        self.end_peek();
        let focus = self.focus_layout(self.living.hovering && !self.expanded);
        let name = self.resting_name();
        let now = Instant::now();
        {
            let mut scene = self.scene.borrow_mut();
            scene.name = name;
            let (state, w, h) = if let Some((w, h)) = focus {
                (IslandState::Info, w, h)
            } else if self.mascot {
                scene
                    .face
                    .show_mini(self.sleepy, face_animate, Some(d), self.motion.reduced, now);
                (IslandState::Mini, 120.0, 32.0)
            } else {
                (IslandState::Info, self.living.notch_width, 36.0)
            };
            scene.host.animate_to(state, w, h, d, Ease::Accelerate, now);
        }
        self.kick();
        if !self.scene.borrow().host.is_animating() {
            self.settled();
        }
    }

    /// A face popped up, or the one for the mouse.
    pub(super) fn react(&mut self, reaction: Reaction) {
        kill_timer(self.main, PEEK_TIMER);
        self.end_peek();
        self.stop_tuck_timer();
        self.slide_to(false);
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
}
