//! Animation: values that are worked out from the time that passed (`Controls/Anim.cs`, `FluentEase.cs`).
//! A window owns one [`Animator`], runs a [`FRAME_TIMER_MS`] timer while [`Animator::is_active`] says so, and calls
//! [`Animator::tick`] from it. Nothing here reads the clock, so tests need no waiting.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::time::{Duration, Instant};

pub const ANIM_TIMER_ID: usize = 0x4746_0102;
pub const FRAME_TIMER_MS: u32 = 10;

/// What one animated number belongs to; each window numbers its own.
pub type AnimKey = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ease {
    #[default]
    Linear,
    /// `FluentEase.Decelerate`, a cubic bezier (0.2, 0) (0, 1).
    Decelerate,
    /// `FluentEase.Accelerate`, (1, 0) (0.8, 1).
    Accelerate,
    /// WPF `SineEase`, in and out.
    SineInOut,
}

impl Ease {
    pub fn sample(self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.0 || x >= 1.0 {
            return x;
        }
        match self {
            Self::Linear => x,
            Self::Decelerate => fluent(x, 0.2, 0.0, 0.0, 1.0),
            Self::Accelerate => fluent(x, 1.0, 0.0, 0.8, 1.0),
            Self::SineInOut => 0.5 * (1.0 - (PI * x).cos()),
        }
    }
}

/// The solver of `FluentEase.cs`: Newton's method, then bisection where the curve is too flat for it.
fn fluent(x: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let bezier = |t: f64, a: f64, b: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let slope = |t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * x1 + 6.0 * u * t * (x2 - x1) + 3.0 * t * t * (1.0 - x2)
    };
    let mut t = x;
    for _ in 0..8 {
        let error = bezier(t, x1, x2) - x;
        if error.abs() < 1e-6 {
            return bezier(t, y1, y2);
        }
        let d = slope(t);
        if d.abs() < 1e-6 {
            break;
        }
        t -= error / d;
    }
    let (mut low, mut high) = (0.0, 1.0);
    t = x;
    for _ in 0..30 {
        let v = bezier(t, x1, x2);
        if (v - x).abs() < 1e-6 {
            break;
        }
        if v < x {
            low = t;
        } else {
            high = t;
        }
        t = (low + high) / 2.0;
    }
    bezier(t, y1, y2)
}

/// How long things move: the answer of `MotionPolicy`, which the brain sends as the event `motion`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub reduced: bool,
    pub fast: Duration,
    pub normal: Duration,
    pub expand: Duration,
    pub collapse: Duration,
}

impl Motion {
    pub const fn from_millis(
        reduced: bool,
        fast: u64,
        normal: u64,
        expand: u64,
        collapse: u64,
    ) -> Self {
        Self {
            reduced,
            fast: Duration::from_millis(fast),
            normal: Duration::from_millis(normal),
            expand: Duration::from_millis(expand),
            collapse: Duration::from_millis(collapse),
        }
    }
}

struct Track {
    start: Instant,
    /// Time in ms and value; the first is at 0.
    frames: Vec<(f64, f64)>,
    ease: Ease,
    /// Goes there and back for ever (the blinking alert border).
    forever: bool,
}

impl Track {
    fn length(&self) -> f64 {
        self.frames.last().map_or(0.0, |f| f.0)
    }

    /// The curve applies to each part between two frames.
    fn at(&self, now: Instant) -> f64 {
        let mut ms = now.saturating_duration_since(self.start).as_secs_f64() * 1000.0;
        let length = self.length();
        if self.forever && length > 0.0 {
            ms %= length * 2.0;
            if ms > length {
                ms = length * 2.0 - ms;
            }
        }
        let next = self.frames.iter().position(|f| f.0 > ms);
        match next {
            None => self.frames.last().map_or(0.0, |f| f.1),
            Some(0) => self.frames[0].1,
            Some(i) => {
                let (from_ms, from) = self.frames[i - 1];
                let (to_ms, to) = self.frames[i];
                from + (to - from) * self.ease.sample((ms - from_ms) / (to_ms - from_ms))
            }
        }
    }
}

#[derive(Default)]
pub struct Animator {
    tracks: BTreeMap<AnimKey, Track>,
    values: BTreeMap<AnimKey, f64>,
    /// Keys that finished the moment they were started; reported by the next [`Animator::tick`].
    done: Vec<AnimKey>,
    /// Values that are not what [`Animator::take_changed`] last saw.
    changed: BTreeSet<AnimKey>,
}

impl Animator {
    pub fn new() -> Self {
        Self::default()
    }

    /// From the value on screen to `to`. Zero duration sets it at once and still reports "finished".
    pub fn to(&mut self, key: AnimKey, to: f64, dur: Duration, ease: Ease, now: Instant) {
        let from = self
            .tracks
            .get(&key)
            .map(|t| t.at(now))
            .unwrap_or_else(|| self.value(key));
        let ms = dur.as_secs_f64() * 1000.0;
        self.run(key, vec![(0.0, from), (ms, to)], ease, false, now);
    }

    /// Key frames `(ms, value)` in rising order. Without a frame at 0 it starts from the value on screen.
    pub fn keys(&mut self, key: AnimKey, frames: &[(f64, f64)], ease: Ease, now: Instant) {
        let mut all = Vec::with_capacity(frames.len() + 1);
        if frames.first().is_none_or(|f| f.0 > 0.0) {
            let from = self
                .tracks
                .get(&key)
                .map(|t| t.at(now))
                .unwrap_or_else(|| self.value(key));
            all.push((0.0, from));
        }
        all.extend_from_slice(frames);
        self.run(key, all, ease, false, now);
    }

    /// From `from` to `to` and back for ever, `half` each way, until [`Animator::stop`].
    pub fn repeat(
        &mut self,
        key: AnimKey,
        from: f64,
        to: f64,
        half: Duration,
        ease: Ease,
        now: Instant,
    ) {
        let ms = half.as_secs_f64() * 1000.0;
        self.run(key, vec![(0.0, from), (ms, to)], ease, true, now);
    }

    fn run(
        &mut self,
        key: AnimKey,
        frames: Vec<(f64, f64)>,
        ease: Ease,
        forever: bool,
        now: Instant,
    ) {
        self.done.retain(|k| *k != key);
        let track = Track {
            start: now,
            frames,
            ease,
            forever,
        };
        if track.length() <= 0.0 {
            self.tracks.remove(&key);
            self.set(key, track.frames.last().map_or(0.0, |f| f.1));
            self.done.push(key);
        } else {
            self.set(key, track.at(now));
            self.tracks.insert(key, track);
        }
    }

    /// Ends whatever runs on `key` without reporting it, and sets the value.
    pub fn stop(&mut self, key: AnimKey, value: f64) {
        self.tracks.remove(&key);
        self.done.retain(|k| *k != key);
        self.set(key, value);
    }

    fn set(&mut self, key: AnimKey, value: f64) {
        if self.values.insert(key, value) != Some(value) {
            self.changed.insert(key);
        }
    }

    /// The values that changed since the last call. A frame in which none did needs no new picture.
    pub fn take_changed(&mut self) -> BTreeSet<AnimKey> {
        std::mem::take(&mut self.changed)
    }

    /// The value of the last frame; 0 for a key never used.
    pub fn value(&self, key: AnimKey) -> f64 {
        self.value_or(key, 0.0)
    }

    pub fn value_or(&self, key: AnimKey, default: f64) -> f64 {
        self.values.get(&key).copied().unwrap_or(default)
    }

    /// Moves every value to `now` and returns the keys that finished; the owner then runs what comes next.
    pub fn tick(&mut self, now: Instant) -> Vec<AnimKey> {
        let mut finished = std::mem::take(&mut self.done);
        for (&key, track) in &self.tracks {
            let value = track.at(now);
            if self.values.insert(key, value) != Some(value) {
                self.changed.insert(key);
            }
            let ms = now.saturating_duration_since(track.start).as_secs_f64() * 1000.0;
            if !track.forever && ms >= track.length() {
                finished.push(key);
            }
        }
        for key in &finished {
            self.tracks.remove(key);
        }
        finished
    }

    /// Whether the frame timer is needed.
    pub fn is_active(&self) -> bool {
        !self.tracks.is_empty() || !self.done.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_curves_match_the_app() {
        for ease in [
            Ease::Linear,
            Ease::Decelerate,
            Ease::Accelerate,
            Ease::SineInOut,
        ] {
            assert_eq!(ease.sample(0.0), 0.0);
            assert_eq!(ease.sample(1.0), 1.0);
        }
        // Worked out from the bezier formula: t = 0.5 gives x, then y.
        let y = |x1: f64, x2: f64, t: f64| {
            let u = 1.0 - t;
            (
                3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t,
                3.0 * u * t * t + t * t * t,
            )
        };
        for t in [0.1, 0.5, 0.9] {
            let (x, want) = y(0.2, 0.0, t);
            assert!(
                (Ease::Decelerate.sample(x) - want).abs() < 1e-4,
                "decelerate {t}"
            );
            let (x, want) = y(1.0, 0.8, t);
            assert!(
                (Ease::Accelerate.sample(x) - want).abs() < 1e-4,
                "accelerate {t}"
            );
        }
        assert!((Ease::SineInOut.sample(0.5) - 0.5).abs() < 1e-9);
        assert!(Ease::Decelerate.sample(0.5) > 0.8 && Ease::Accelerate.sample(0.5) < 0.2);
    }

    #[test]
    fn a_new_target_takes_over_from_the_value_on_screen() {
        let mut a = Animator::new();
        let start = Instant::now();
        a.stop(1, 0.0);
        a.to(1, 100.0, ms(100), Ease::Linear, start);
        assert_eq!(a.value(1), 0.0, "the first frame shows time zero");
        a.to(1, 0.0, ms(100), Ease::Linear, start + ms(40));
        assert!((a.value(1) - 40.0).abs() < 1e-9, "no jump: {}", a.value(1));
        assert!(a.tick(start + ms(90)).is_empty());
        assert!((a.value(1) - 20.0).abs() < 1e-9);
        assert_eq!(a.tick(start + ms(140)), [1]);
        assert_eq!(a.value(1), 0.0);
        assert!(!a.is_active());
    }

    #[test]
    fn a_very_late_frame_lands_on_the_end() {
        let mut a = Animator::new();
        let start = Instant::now();
        a.to(2, 5.0, ms(100), Ease::Decelerate, start);
        assert_eq!(a.tick(start + Duration::from_secs(10)), [2]);
        assert_eq!(a.value(2), 5.0);
    }

    #[test]
    fn key_frames_are_eased_part_by_part() {
        let mut a = Animator::new();
        let start = Instant::now();
        a.keys(
            3,
            &[(0.0, 1.0), (70.0, 0.1), (140.0, 1.0), (200.0, 1.0)],
            Ease::Linear,
            start,
        );
        a.tick(start + ms(35));
        assert!((a.value(3) - 0.55).abs() < 1e-9);
        a.tick(start + ms(70));
        assert!((a.value(3) - 0.1).abs() < 1e-9);
        assert_eq!(a.tick(start + ms(200)), [3]);
        // Without a frame at zero it starts from where it is.
        a.keys(3, &[(100.0, 3.0)], Ease::Linear, start);
        a.tick(start + ms(50));
        assert!((a.value(3) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn zero_duration_sets_the_end_and_still_reports_finished() {
        let mut a = Animator::new();
        let now = Instant::now();
        a.to(4, 7.0, Duration::ZERO, Ease::Linear, now);
        assert_eq!(a.value(4), 7.0);
        assert!(a.is_active(), "one frame is needed to report it");
        assert_eq!(a.tick(now), [4]);
        assert!(!a.is_active());
    }

    #[test]
    fn the_brain_decides_how_long() {
        let off = Motion::from_millis(true, 0, 0, 0, 0);
        let battery = Motion::from_millis(true, 0, 0, 120, 120);
        let mut a = Animator::new();
        let now = Instant::now();
        a.to(5, 1.0, off.expand, Ease::Decelerate, now);
        assert_eq!(a.value(5), 1.0);
        a.to(5, 0.0, battery.collapse, Ease::Accelerate, now);
        assert!(a.tick(now + ms(119)).is_empty());
        assert_eq!(a.tick(now + ms(120)), [5]);
    }

    #[test]
    fn a_repeating_value_goes_there_and_back_until_stopped() {
        let mut a = Animator::new();
        let start = Instant::now();
        a.repeat(6, 1.0, 0.0, ms(100), Ease::Linear, start);
        assert!(a.tick(start + ms(150)).is_empty());
        assert!((a.value(6) - 0.5).abs() < 1e-9);
        a.tick(start + ms(200));
        assert!((a.value(6) - 1.0).abs() < 1e-9);
        a.stop(6, 0.0);
        assert!(!a.is_active());
    }
}
