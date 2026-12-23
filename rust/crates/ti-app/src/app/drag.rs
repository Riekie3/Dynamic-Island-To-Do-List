//! Dragging the resting island to another place (`OnPlacePress` to `Hop`). Where it lands is the brain's answer to the
//! question `snap`; the saved place belongs to the resting size.

use std::time::{Duration, Instant};

use ti_bridge::{Command, Question};
use ti_ui::anim::Ease;
use ti_win::message_window::kill_timer;

use super::{App, PEEK_TIMER};

/// The face stays excited while it is carried: its hold is restarted at most this often.
const EXCITED_EVERY: Duration = Duration::from_millis(400);

/// A drag under way.
pub struct Drag {
    /// The saved place before it, restored when the drag is cancelled.
    before: (i32, i32),
    at: (i32, i32),
    /// The resting pill on its monitor (DIPs) when the button went down.
    pill: (f64, f64),
    edge: String,
    excited: Instant,
}

impl App {
    pub(super) fn drag_begin(&mut self) {
        let Some(placement) = self.placement else {
            return;
        };
        kill_timer(self.main, PEEK_TIMER);
        self.send(&Command::Interaction);
        let now = Instant::now();
        if self.mascot {
            self.send(&Command::RequestFace { name: "Excited" });
        }
        self.drag = Some(Drag {
            before: self.living.offsets,
            at: self.living.offsets,
            pill: placement.pill,
            edge: String::new(),
            excited: now,
        });
        self.hop(true);
        self.log("island drag started");
    }

    /// The pointer is `dx`, `dy` screen pixels from where the button went down.
    pub(super) fn drag_move(&mut self, dx: i32, dy: i32) {
        let Some(scale) = self.placement.map(|p| p.scale) else {
            return;
        };
        let Some(drag) = self.drag.as_ref() else {
            return;
        };
        let question = Question::Snap {
            left: drag.pill.0 + f64::from(dx) / scale,
            top: drag.pill.1 + f64::from(dy) / scale,
        };
        let Some(reply) = self.bridge.query(&question).filter(|r| r["ok"] == true) else {
            return;
        };
        let number = |key: &str| reply[key].as_i64().and_then(|n| i32::try_from(n).ok());
        let (Some(offset), Some(top)) = (number("offset"), number("top")) else {
            return;
        };
        let excite = self.mascot
            && self
                .drag
                .as_ref()
                .is_some_and(|d| d.excited.elapsed() > EXCITED_EVERY);
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.edge = reply["edge"].as_str().unwrap_or_default().to_owned();
        let moved = drag.at != (offset, top);
        drag.at = (offset, top);
        if excite {
            drag.excited = Instant::now();
            self.send(&Command::KeepFace { name: "Excited" });
        }
        if moved {
            self.send(&Command::PreviewPosition { offset, top });
            self.then(Self::place);
        }
    }

    /// `keep` false: the mouse was taken away (Alt+Tab, another window, a lock screen), so the island goes back.
    pub(super) fn drag_end(&mut self, keep: bool) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let (offset, top) = drag.at;
        if !keep {
            let (offset, top) = drag.before;
            self.send(&Command::PreviewPosition { offset, top });
            self.then(Self::place);
            self.log("island drag cancelled");
            return;
        }
        self.hop(false);
        if self.mascot {
            self.send(&Command::RequestFace { name: "Happy" });
        }
        let edge = if drag.edge.is_empty() {
            "None"
        } else {
            &drag.edge
        };
        self.log(&format!(
            "island moved: offset {offset}, top {top}, edge {edge}"
        ));
        if drag.at != drag.before {
            self.living.offsets = drag.at;
            self.send(&Command::SavePosition { offset, top });
        }
    }

    /// Pick-up: a quick dip; drop: a small bounce. Nothing with reduced motion.
    fn hop(&mut self, lift: bool) {
        if self.motion.reduced {
            return;
        }
        let frames: &[(f64, f64)] = if lift {
            &[(0.0, 0.0), (90.0, 3.0), (180.0, 0.0)]
        } else {
            &[
                (0.0, 0.0),
                (80.0, 4.0),
                (170.0, -1.0),
                (260.0, 1.0),
                (340.0, 0.0),
            ]
        };
        let ease = if lift { Ease::Decelerate } else { Ease::Linear };
        self.scene
            .borrow_mut()
            .anim
            .keys(super::window::TUCK_Y, frames, ease, Instant::now());
        self.kick();
    }
}
