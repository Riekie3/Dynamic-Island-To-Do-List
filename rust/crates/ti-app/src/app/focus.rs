//! The focus pill (`OnFocusChanged`, `ApplyFocusLayout`, `BuildFocusButtons`): while a focus session runs it is what the
//! resting island shows. The brain keeps the time and says when a new minute has begun.

use std::time::{Duration, Instant};

use ti_bridge::{Command, FocusBar};
use ti_ui::anim::Ease;
use ti_ui::widget::WidgetId;

use super::App;
use crate::island::alert::Button;
use crate::island::focus;
use crate::island::host::IslandState;

/// The pill as the island draws it.
pub struct Pill {
    pub words: String,
    pub fraction: f64,
    pub buttons: Vec<Button>,
    pub ids: Vec<WidgetId>,
    pub layout: focus::Layout,
}

fn button(text: &str, name: &str, primary: bool) -> Button {
    Button {
        text: text.into(),
        name: name.into(),
        primary,
    }
}

/// `FocusName`.
pub fn name_of(s: &FocusBar) -> String {
    format!(
        "TaskIsland focus: {} minute{} left{}, {}",
        s.minutes,
        if s.minutes == 1 { "" } else { "s" },
        if s.paused { ", paused" } else { "" },
        s.title
    )
}

impl App {
    /// What a screen reader calls the resting island.
    pub(super) fn resting_name(&self) -> String {
        match &self.living.focus {
            Some(s) => name_of(s),
            None => format!("TaskIsland: {}", self.scene.borrow().info.text),
        }
    }

    /// Fills the pill for rest or for the mouse on it and returns the island's size (design units).
    pub(super) fn focus_layout(&mut self, hover: bool) -> Option<(f64, f64)> {
        let s = self.living.focus.as_ref()?;
        let words = if hover {
            format!("{} \u{b7} {}", s.words, s.title)
        } else {
            s.words.clone()
        };
        let buttons = if hover {
            vec![
                if s.paused {
                    button("Resume", "Resume focus", true)
                } else {
                    button("Pause", "Pause focus", true)
                },
                button("+5 min", "Add 5 minutes", false),
                button("Stop", "Stop focus", false),
            ]
        } else {
            Vec::new()
        };
        let layout = focus::layout(&words, &buttons, self.mascot);
        let size = (f64::from(layout.island.0), f64::from(layout.island.1));
        let mut scene = self.scene.borrow_mut();
        let ids = match scene.focus.take() {
            Some(old) if old.ids.len() == buttons.len() => old.ids,
            _ => buttons.iter().map(|_| WidgetId::next()).collect(),
        };
        scene.focus = Some(Pill {
            words,
            fraction: s.fraction,
            buttons,
            ids,
            layout,
        });
        Some(size)
    }

    /// The session started, stopped, paused, resumed, got more time, or the shown minute changed.
    pub(super) fn focus_changed(&mut self, now_on: Option<FocusBar>) {
        let was = self.living.focus.take();
        self.living.focus = now_on;
        let on = self.living.focus.is_some();
        if !on {
            // The pill goes with the session, whatever the island shows just now.
            self.scene.borrow_mut().focus = None;
        }
        if was.is_some() != on {
            self.send(&Command::Suppress {
                reason: "Focus",
                on,
            });
        }
        if was.is_none() && !on {
            return;
        }
        self.stop_tuck_timer();
        if self.living.tucked && on {
            self.slide_to(false);
        }
        // The panel or a reminder has the notch: closing it draws the pill.
        if self.expanded || self.alerts.shown() || !self.shown {
            return;
        }
        if on != was.is_some() {
            // A face on the screen finishes first.
            if self.scene.borrow().host.state() == IslandState::Reaction
                && self.living.face.is_some()
            {
                return;
            }
            if self.living.hovering {
                self.info_pill();
            } else {
                self.rest(true);
            }
            return;
        }
        let pause_changed = was
            .zip(self.living.focus.as_ref())
            .is_some_and(|(a, b)| a.paused != b.paused);
        let hover = self
            .scene
            .borrow()
            .focus
            .as_ref()
            .is_some_and(|p| !p.buttons.is_empty());
        // A face may be on the island: the new words wait with the pill.
        let resting = self.scene.borrow().host.state() == IslandState::Info;
        if let Some((w, h)) = self.focus_layout(hover)
            && resting
        {
            let name = self.resting_name();
            let mut scene = self.scene.borrow_mut();
            scene.name = name;
            if pause_changed || hover {
                scene.host.animate_to(
                    IslandState::Info,
                    w,
                    h,
                    Duration::ZERO,
                    Ease::Decelerate,
                    Instant::now(),
                );
            }
        }
        self.redraw();
    }

    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    pub(super) fn test_hover(&mut self, on: bool) {
        self.living.pinned_pointer = on;
        if on {
            self.mouse_entered();
        } else {
            self.mouse_left();
        }
    }

    /// A button of the focus pill.
    pub(super) fn focus_button(&mut self, index: usize) {
        let Some(name) = self
            .scene
            .borrow()
            .focus
            .as_ref()
            .and_then(|p| p.buttons.get(index))
            .map(|b| b.name.clone())
        else {
            return;
        };
        self.log(&format!("focus pill button: {name}"));
        self.send(&match index {
            0 if name == "Resume focus" => Command::FocusResume,
            0 => Command::FocusPause,
            1 => Command::FocusAdd { minutes: 5 },
            _ => Command::FocusStop,
        });
    }
}
