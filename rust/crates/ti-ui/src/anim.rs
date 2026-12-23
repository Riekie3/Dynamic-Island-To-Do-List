//! Easing curves, one animation track, and the per-window animator that runs tracks on a frame timer.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::time::Instant;

use crate::window::WindowContext;

/// Win32 timer ID used by [`Animator`] while tracks are running.
pub const ANIM_TIMER_ID: usize = 0x4746_0102;
/// The least one frame moves an animation on, in milliseconds (60 Hz).
pub const ANIM_TICK_MS: u32 = 16;
/// Period of the timers that drive animations. Windows rounds a period up to
/// its 15.6 ms clock tick, so 16 ms would skip every other tick and run at an
/// uneven 40 Hz. Anything shorter gives one frame per tick.
pub const FRAME_TIMER_MS: u32 = 10;
/// The most one frame may move an animation on, so a slow frame does not make
/// it jump to its end.
const MAX_FRAME_MS: f64 = 33.0;

/// Easing curves ported from `Themes/AnimationHelper.cs`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ease {
    Linear,
    #[default]
    CubicOut,
    CubicIn,
    /// WPF `BackEase { EasingMode = EaseOut, Amplitude }`.
    BackOut {
        amplitude: f64,
    },
    /// WPF `SineEase { EasingMode = EaseInOut }`.
    SineInOut,
}

impl Ease {
    /// Evaluates the easing function for normalized progress `t` in `0.0..=1.0`.
    pub fn sample(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::CubicOut => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
            Self::CubicIn => t * t * t,
            Self::BackOut { amplitude } => {
                // WPF BackEase EaseInCore(x) = x^3 - x * amplitude * sin(x * PI)
                // EaseOut(t) = 1 - EaseInCore(1 - t)
                let u = 1.0 - t;
                let a = amplitude.max(0.0);
                1.0 - (u * u * u - u * a * (u * PI).sin())
            }
            Self::SineInOut => 0.5 * (1.0 - (PI * t).cos()),
        }
    }
}

/// One active scalar animation track.
pub struct Track {
    from: f64,
    to: f64,
    duration_ms: f64,
    delay_ms: f64,
    elapsed_ms: f64,
    ease: Ease,
    auto_reverse: bool,
    current: f64,
    finished: bool,
    on_completed: Option<Box<dyn FnOnce()>>,
}

impl Track {
    /// Starts a track from `from` to `to` over `duration_ms`. If `duration_ms <= 0.0`,
    /// the track finishes immediately at its final value.
    pub fn new(from: f64, to: f64, duration_ms: f64, ease: Ease) -> Self {
        let mut track = Self {
            from,
            to,
            duration_ms: duration_ms.max(0.0),
            delay_ms: 0.0,
            elapsed_ms: 0.0,
            ease,
            auto_reverse: false,
            current: from,
            finished: false,
            on_completed: None,
        };
        if track.duration_ms <= 0.0 {
            track.current = to;
            track.finished = true;
        }
        track
    }

    pub fn with_delay(mut self, delay_ms: f64) -> Self {
        self.delay_ms = delay_ms.max(0.0);
        self
    }

    pub fn with_auto_reverse(mut self, auto_reverse: bool) -> Self {
        self.auto_reverse = auto_reverse;
        if self.finished && auto_reverse {
            self.current = self.from;
        }
        self
    }

    pub fn with_on_completed(mut self, cb: impl FnOnce() + 'static) -> Self {
        self.on_completed = Some(Box::new(cb));
        self
    }

    pub fn value(&self) -> f64 {
        self.current
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Advances the track by `dt_ms` milliseconds and returns `true` if finished.
    pub fn advance(&mut self, dt_ms: f64) -> bool {
        if self.finished {
            return true;
        }
        self.elapsed_ms += dt_ms.max(0.0);
        if self.elapsed_ms < self.delay_ms {
            self.current = self.from;
            return false;
        }
        let active = self.elapsed_ms - self.delay_ms;
        let total = if self.auto_reverse {
            self.duration_ms * 2.0
        } else {
            self.duration_ms
        };
        if active >= total {
            self.current = if self.auto_reverse {
                self.from
            } else {
                self.to
            };
            self.finished = true;
            return true;
        }
        let raw_t = if self.auto_reverse {
            if active <= self.duration_ms {
                active / self.duration_ms
            } else {
                1.0 - (active - self.duration_ms) / self.duration_ms
            }
        } else {
            active / self.duration_ms
        };
        let eased = self.ease.sample(raw_t);
        self.current = self.from + (self.to - self.from) * eased;
        false
    }

    fn take_completed(&mut self) -> Option<Box<dyn FnOnce()>> {
        self.on_completed.take()
    }
}

/// Manages a window's active animation tracks, driving [`ANIM_TIMER_ID`] at
/// 16 ms only while at least one track is running.
#[derive(Default)]
pub struct Animator {
    tracks: BTreeMap<u64, Track>,
    values: BTreeMap<u64, f64>,
    timer_running: bool,
    last_frame: Option<Instant>,
}

impl Animator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        !self.tracks.is_empty()
    }

    pub fn timer_running(&self) -> bool {
        self.timer_running
    }

    /// Reads the current value of `key` (either from an active track or the
    /// last held value), falling back to `default`.
    pub fn value(&self, key: u64, default: f64) -> f64 {
        if let Some(track) = self.tracks.get(&key) {
            track.value()
        } else {
            self.values.get(&key).copied().unwrap_or(default)
        }
    }

    /// Sets `key` immediately and cancels any running track for `key`.
    pub fn set_immediate(&mut self, key: u64, value: f64, window: Option<&WindowContext>) {
        self.tracks.remove(&key);
        self.values.insert(key, value);
        self.sync_timer(window);
    }

    /// Starts (or replaces) an animation track under `key`. If the track is
    /// already finished (e.g. animations disabled), snaps immediately and fires
    /// its completion callback without starting the timer.
    pub fn start(&mut self, key: u64, mut track: Track, window: Option<&WindowContext>) {
        if track.is_finished() {
            self.tracks.remove(&key);
            self.values.insert(key, track.value());
            self.sync_timer(window);
            if let Some(cb) = track.take_completed() {
                cb();
            }
            return;
        }
        self.values.insert(key, track.value());
        self.tracks.insert(key, track);
        self.sync_timer(window);
    }

    /// Whether `key` is the only track still running.
    pub fn runs_only(&self, key: u64) -> bool {
        self.tracks.len() == 1 && self.tracks.contains_key(&key)
    }

    /// [`Animator::tick`] by the time that really passed since the last frame.
    /// Windows often delivers the 16 ms timer late, so counting timer messages
    /// would play every animation in slow motion.
    pub fn tick_frame(&mut self, window: Option<&WindowContext>) -> bool {
        let now = Instant::now();
        let elapsed = self
            .last_frame
            .replace(now)
            .map_or(0.0, |last| now.duration_since(last).as_secs_f64() * 1000.0);
        self.tick(elapsed.clamp(f64::from(ANIM_TICK_MS), MAX_FRAME_MS), window)
    }

    /// Advances all active tracks by `dt_ms`, runs any completion callbacks,
    /// stops the timer when idle, and returns `true` if anything updated.
    pub fn tick(&mut self, dt_ms: f64, window: Option<&WindowContext>) -> bool {
        if self.tracks.is_empty() {
            self.sync_timer(window);
            return false;
        }
        let mut finished_keys = Vec::new();
        for (&key, track) in &mut self.tracks {
            let done = track.advance(dt_ms);
            self.values.insert(key, track.value());
            if done {
                finished_keys.push(key);
            }
        }
        let mut callbacks = Vec::new();
        for key in finished_keys {
            if let Some(mut track) = self.tracks.remove(&key)
                && let Some(cb) = track.take_completed()
            {
                callbacks.push(cb);
            }
        }
        self.sync_timer(window);
        for cb in callbacks {
            cb();
        }
        true
    }

    fn sync_timer(&mut self, window: Option<&WindowContext>) {
        let should_run = !self.tracks.is_empty();
        if should_run && !self.timer_running {
            self.timer_running = true;
            // The first frame moves on by one tick however long the window took to
            // get ready, so a popup does not appear already part-way through.
            self.last_frame = None;
            if let Some(win) = window {
                win.set_timer(ANIM_TIMER_ID, FRAME_TIMER_MS);
            }
        } else if !should_run && self.timer_running {
            self.timer_running = false;
            if let Some(win) = window {
                win.kill_timer(ANIM_TIMER_ID);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_starts_at_zero_ends_at_one_and_back_out_overshoots() {
        assert_eq!(Ease::CubicOut.sample(0.0), 0.0);
        assert!((Ease::CubicOut.sample(0.5) - 0.875).abs() < 1e-9);
        assert_eq!(Ease::CubicOut.sample(1.0), 1.0);
        let back = Ease::BackOut { amplitude: 0.18 };
        assert!(back.sample(0.75) > 1.0);
        assert_eq!(back.sample(1.0), 1.0);
    }

    #[test]
    fn a_late_frame_moves_an_animation_on_by_the_time_that_passed() {
        let mut anim = Animator::new();
        anim.start(1, Track::new(0.0, 1000.0, 1000.0, Ease::Linear), None);
        assert!(anim.runs_only(1));
        std::thread::sleep(std::time::Duration::from_millis(30));
        anim.tick_frame(None);
        let first = anim.value(1, 0.0);
        assert!(
            (15.9..=16.1).contains(&first),
            "first frame is one tick: {first}"
        );
        std::thread::sleep(std::time::Duration::from_millis(25));
        anim.tick_frame(None);
        let late = anim.value(1, 0.0) - first;
        assert!((24.9..=33.1).contains(&late), "{late}");
        std::thread::sleep(std::time::Duration::from_millis(100));
        anim.tick_frame(None);
        let stalled = anim.value(1, 0.0) - first - late;
        assert!(
            (32.9..=33.1).contains(&stalled),
            "a stall moves it on by at most 33 ms: {stalled}"
        );
        anim.start(2, Track::new(0.0, 1.0, 100.0, Ease::Linear), None);
        assert!(!anim.runs_only(1));
    }
}
