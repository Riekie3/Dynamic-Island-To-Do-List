//! The reminder pill (`ShowReminderAlert` to `PulseReminder`): the small island widens, shows the task and its
//! buttons for a few seconds and goes back.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ti_bridge::{Command, PillButton, Question};
use ti_ui::anim::Ease;
use ti_ui::widget::WidgetId;
use ti_win::message_window::{kill_timer, set_timer};

use super::{ALERT_TIMER, App, INCOMING};
use crate::island::alert::{self, Button};
use crate::island::host::{COMPACT_SCALE, HOST_WIDTH, IslandState};

const TIME: u32 = 5_000;
const TIME_WITH_BUTTONS: u32 = 10_000;

/// A reminder the brain asked a pill for.
pub struct Notice {
    pub id: i32,
    pub text: String,
    pub list: Option<i64>,
    pub buttons: Vec<PillButton>,
}

/// The pill as the island draws it.
pub struct Pill {
    pub text: String,
    pub dot: ti_ui::graphics::Color,
    pub width: f32,
    pub buttons: Vec<Button>,
    pub ids: Vec<WidgetId>,
    pub layout: alert::Layout,
}

#[derive(Default)]
pub struct Alerts {
    current: Option<Notice>,
    /// The seconds are over but the mouse is on it.
    pub held: bool,
    queue: VecDeque<Notice>,
    pub enabled: bool,
    pub blink: bool,
    /// The setting "Reminder width", for the log.
    pub percent: i32,
    /// Pulse once the pill has its width (only without the blinking border).
    pub pulse_after: bool,
}

impl Alerts {
    pub fn shown(&self) -> bool {
        self.current.is_some()
    }

    pub fn list(&self) -> Option<i64> {
        self.current.as_ref().and_then(|n| n.list)
    }
}

impl App {
    /// Takes up what `ask` accepted.
    pub(super) fn alerts_asked(&mut self) {
        // One asked for during the start waits until the island is on the screen.
        if !self.shown {
            return;
        }
        for notice in INCOMING.take() {
            self.show_alert(notice);
        }
    }

    fn show_alert(&mut self, notice: Notice) {
        if self.expanded || !self.living.visible {
            // It changed since the question was answered: the panel says it.
            self.send(&Command::AlertHandedOver { alert: notice.id });
            return;
        }
        // A second reminder while the mouse is on the first waits its turn; otherwise the newer one replaces it.
        if self.alerts.shown() && self.living.hovering {
            self.log(&format!("reminder pill alert queued: \"{}\"", notice.text));
            self.alerts.queue.push_back(notice);
            return;
        }
        kill_timer(self.main, super::PEEK_TIMER);
        self.end_peek();
        self.stop_tuck_timer();
        self.slide_to(false);
        self.send(&Command::FaceEnd);
        self.living.face = None;
        self.alerts.held = false;

        let width = self
            .bridge
            .query(&Question::AlertWidth)
            .and_then(|v| v["width"].as_f64())
            .unwrap_or_else(|| (self.living.notch_width + 200.0).min(420.0));
        self.set_width(width * COMPACT_SCALE);

        let buttons: Vec<Button> = notice
            .buttons
            .iter()
            .map(|b| Button {
                text: b.text.clone(),
                name: b.name.clone(),
                primary: b.primary,
            })
            .collect();
        let layout = alert::layout(width as f32, &notice.text, &buttons);
        let height = f64::from(layout.size.1);
        let now = Instant::now();
        {
            let mut scene = self.scene.borrow_mut();
            let dot = notice
                .list
                .and_then(|id| scene.panel.list_colour(id))
                .unwrap_or(scene.theme.accent);
            scene.name = format!("TaskIsland reminder: {}", notice.text);
            scene.alert = Some(Pill {
                text: notice.text.clone(),
                dot,
                width: width as f32,
                ids: buttons.iter().map(|_| WidgetId::next()).collect(),
                buttons,
                layout,
            });
            scene.pointer = alert::Pointer::default();
            if self.alerts.blink {
                scene.host.start_alert_border(!self.motion.reduced, now);
            }
            let morph = if self.motion.reduced {
                Duration::ZERO
            } else {
                self.motion.expand
            };
            scene.host.animate_to(
                IslandState::Info,
                width,
                height,
                morph,
                Ease::Decelerate,
                now,
            );
        }
        let border = match (self.alerts.blink, self.motion.reduced) {
            (false, _) => "",
            (true, true) => ", red border steady",
            (true, false) => ", red border blinking",
        };
        self.log(&format!(
            "reminder pill alert: \"{}\" width {width:.0} ({}% setting, window {:.0}){border}",
            notice.text, self.alerts.percent, self.window_width
        ));
        self.alerts.pulse_after = !self.alerts.blink;
        let time = if notice.buttons.is_empty() {
            TIME
        } else {
            TIME_WITH_BUTTONS
        };
        set_timer(self.main, ALERT_TIMER, time);
        self.alerts.current = Some(notice);
        self.kick();
        if !self.scene.borrow().host.is_animating() {
            self.alert_arrived();
        }
    }

    /// The pill has its width.
    pub(super) fn alert_arrived(&mut self) {
        if std::mem::take(&mut self.alerts.pulse_after) {
            self.pulse_reminder();
        }
    }

    pub(super) fn alert_due(&mut self) {
        kill_timer(self.main, ALERT_TIMER);
        if self.living.hovering {
            self.alerts.held = true; // the mouse keeps it open until it leaves
        } else {
            self.end_alert(true);
        }
    }

    /// A button was pressed: the pill goes back to rest first, then the action runs.
    pub(super) fn alert_button(&mut self, index: usize) {
        let Some(notice) = self.alerts.current.as_ref() else {
            return;
        };
        let Some(button) = notice.buttons.get(index) else {
            return;
        };
        let (alert, name) = (notice.id, button.name.clone());
        self.log(&format!("reminder pill button: {name}"));
        self.end_alert(true);
        self.send(&Command::AlertAction {
            alert,
            index: i32::try_from(index).unwrap_or_default(),
        });
    }

    /// Back to the resting notch. `settle` false: the panel is about to open (or the window hides), so nothing moves
    /// here and the reminders that were waiting go to the panel's bar.
    pub(super) fn end_alert(&mut self, settle: bool) {
        if self.alerts.current.take().is_none() {
            return;
        }
        self.alerts.held = false;
        self.alerts.pulse_after = false;
        kill_timer(self.main, ALERT_TIMER);
        {
            let mut scene = self.scene.borrow_mut();
            scene.alert = None;
            scene.host.stop_alert_border();
        }
        self.log("reminder pill alert ended");
        if !settle {
            while let Some(waiting) = self.alerts.queue.pop_front() {
                self.send(&Command::AlertHandedOver { alert: waiting.id });
            }
            return;
        }
        if self.expanded {
            return;
        }
        if let Some(next) = self.alerts.queue.pop_front() {
            self.show_alert(next);
            return;
        }
        self.rest(true);
    }

    /// Window width for an island this wide on screen: the usual one, or more for a wide pill, with room for the red
    /// glow (or for the pulse, which grows the ring by 12 %), at most the monitor.
    fn set_width(&mut self, island: f64) {
        let need = if self.alerts.blink {
            island + 24.0
        } else {
            island * 1.12 + 24.0
        };
        let mut width = HOST_WIDTH.max(need.ceil());
        if let Some(p) = self.placement {
            width = width.min(p.monitor_width).max(HOST_WIDTH);
        }
        if (width - self.window_width).abs() < 0.5 {
            return;
        }
        self.window_width = width;
        self.place();
        self.log(&format!("window width {width:.0}"));
    }

    /// Back to the usual width once nothing wide is on screen.
    pub(super) fn restore_width(&mut self) {
        if !self.alerts.shown() && self.window_width > HOST_WIDTH {
            self.window_width = HOST_WIDTH;
            self.place();
        }
    }
}
