//! `Controls/FaceRig.cs`: two eyes, a mouth and an accessory. Each part has its pose (where the Mini eyes go), its
//! small life movements, and two slots that swap when the face changes.

use std::time::{Duration, Instant};

use ti_ui::anim::{Animator, Ease};
use ti_ui::graphics::{Brush, Canvas, Color, Rect, Transform2D};

use super::expressions::{
    ACCESSORY, ACCESSORY_OUTLINE, Expressions, FEATURE, GLOW, HEART, LEFT_EYE, MOUTH, NOTCH,
    PartShape, RIGHT_EYE, Reaction, Shape,
};

pub const FRAME: (f32, f32) = (240.0, 64.0);
/// Where the eyes go when the island is small.
const MINI_LEFT: (f64, f64) = (24.0, -12.0);
const MINI_RIGHT: (f64, f64) = (-24.0, -12.0);
const ACCESSORY_DROP: f32 = 3.0;

/// `LifeMove` of `CompanionRules.cs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeMove {
    Blink,
    DoubleBlink,
    GlanceLeft,
    GlanceRight,
    Breathe,
    Squish,
    MouthTwitch,
    AccessoryWiggle,
}

impl LifeMove {
    pub fn from_name(name: &str) -> Option<Self> {
        use LifeMove::*;
        [
            Blink,
            DoubleBlink,
            GlanceLeft,
            GlanceRight,
            Breathe,
            Squish,
            MouthTwitch,
            AccessoryWiggle,
        ]
        .into_iter()
        .find(|m| format!("{m:?}").eq_ignore_ascii_case(name))
    }
}

const LEFT: usize = 0;
const RIGHT: usize = 1;
const MOUTH_PART: usize = 2;
const ACC: usize = 3;
const EYES: [usize; 2] = [LEFT, RIGHT];

/// The animated numbers of one part.
#[derive(Clone, Copy)]
enum Value {
    MicroScaleX,
    MicroScaleY,
    MicroRotate,
    MicroX,
    MicroY,
    PoseX,
    PoseY,
    PoseScale,
    Opacity,
    SlotOpacity0,
    SlotOpacity1,
    SlotScale0,
    SlotScale1,
}

const VALUES: u32 = 16;
const SHAKE: u32 = 4 * VALUES;

fn key(part: usize, value: Value) -> u32 {
    part as u32 * VALUES + value as u32
}

fn slot_keys(part: usize, slot: usize) -> (u32, u32) {
    if slot == 0 {
        (key(part, Value::SlotOpacity0), key(part, Value::SlotScale0))
    } else {
        (key(part, Value::SlotOpacity1), key(part, Value::SlotScale1))
    }
}

struct Part {
    centre: (f32, f32),
    accessory: bool,
    slots: [(Shape, Color); 2],
    current: usize,
}

pub struct FaceRig {
    pub faces: Expressions,
    anim: Animator,
    parts: [Part; 4],
    shown: Option<Reaction>,
    mini: bool,
    busy_until: Option<Instant>,
}

impl Default for FaceRig {
    fn default() -> Self {
        Self::new()
    }
}

impl FaceRig {
    pub fn new() -> Self {
        let faces = Expressions::new();
        let mut anim = Animator::new();
        let empty = faces.empty.clone();
        let part = |centre, accessory| Part {
            centre,
            accessory,
            slots: [(empty.clone(), FEATURE), (empty.clone(), FEATURE)],
            current: 0,
        };
        let parts = [
            part(LEFT_EYE, false),
            part(RIGHT_EYE, false),
            part(MOUTH, false),
            part(ACCESSORY, true),
        ];
        for p in 0..parts.len() {
            for v in [
                Value::MicroScaleX,
                Value::MicroScaleY,
                Value::PoseScale,
                Value::Opacity,
                Value::SlotOpacity0,
                Value::SlotScale0,
                Value::SlotScale1,
            ] {
                anim.stop(key(p, v), 1.0);
            }
        }
        Self {
            faces,
            anim,
            parts,
            shown: None,
            mini: false,
            busy_until: None,
        }
    }

    pub fn shown(&self) -> Option<Reaction> {
        self.shown
    }

    pub fn is_mini(&self) -> bool {
        self.mini
    }

    pub fn needs_frames(&self) -> bool {
        self.anim.is_active()
    }

    pub fn tick(&mut self, now: Instant) {
        self.anim.tick(now);
    }

    /// Whether anything that shows has changed since the last time this was asked.
    pub fn take_changed(&mut self) -> bool {
        let empty = &self.faces.empty;
        self.anim.take_changed().into_iter().any(|key| {
            self.parts
                .get((key / VALUES) as usize)
                .is_none_or(|part| part.slots.iter().any(|(shape, _)| **shape != **empty))
        })
    }

    /// `reduced` is `MotionPolicy.IsReduced`; `arrive` is how long the eyes take back to their places.
    pub fn show(
        &mut self,
        reaction: Reaction,
        animate: bool,
        arrive: Option<Duration>,
        reduced: bool,
        now: Instant,
    ) {
        let e = self.faces.get(reaction);
        let (left, right) = (e.left.clone(), e.right.clone());
        let (mouth, accessory) = (e.mouth.clone(), e.accessory.clone());
        let eyes = if e.eye_colour.is_some() {
            HEART
        } else {
            FEATURE
        };
        let from_mini = self.mini;
        let anim = animate && !reduced;
        self.mini = false;
        self.shown = Some(reaction);
        self.stop_micros();

        let extra = if from_mini && anim { 110.0 } else { 0.0 };
        self.set(LEFT, left, eyes, anim, 0.0, now);
        self.set(RIGHT, right, eyes, anim, 0.0, now);
        self.set(MOUTH_PART, mouth, FEATURE, anim, 30.0 + extra, now);
        self.set(ACC, accessory, FEATURE, anim, 60.0 + extra, now);

        let dur = if anim {
            arrive.filter(|a| !a.is_zero()).unwrap_or(ms(200.0))
        } else {
            Duration::ZERO
        };
        for eye in EYES {
            for (v, to) in [
                (Value::PoseX, 0.0),
                (Value::PoseY, 0.0),
                (Value::PoseScale, 1.0),
            ] {
                self.anim.to(key(eye, v), to, dur, Ease::Decelerate, now);
            }
        }
        if anim {
            let start = (dur.as_secs_f64() * 1000.0).max(200.0) + extra;
            self.play_micros(reaction, start, now);
            // The second blink ends about 2.1 s after the start, the zZ drift 1.4 s, the rest by about 0.9 s.
            let micros = match reaction {
                Reaction::Neutral | Reaction::Happy | Reaction::Curious => 2200.0,
                Reaction::Sleepy => 1500.0,
                _ => 1000.0,
            };
            self.busy_until = Some(now + ms(start + micros));
        }
    }

    pub fn show_mini(
        &mut self,
        sleepy: bool,
        animate: bool,
        duration: Option<Duration>,
        reduced: bool,
        now: Instant,
    ) {
        let anim = animate && !reduced;
        self.stop_micros();
        self.mini = true;
        self.shown = None;
        let (left, right) = if sleepy {
            let face = self.faces.get(Reaction::Sleepy);
            (face.left.clone(), face.right.clone())
        } else {
            (self.faces.dot_left.clone(), self.faces.dot_right.clone())
        };
        let empty = self.faces.empty.clone();
        self.set(LEFT, left, FEATURE, anim, 0.0, now);
        self.set(RIGHT, right, FEATURE, anim, 0.0, now);
        self.set(MOUTH_PART, empty.clone(), FEATURE, anim, 0.0, now);
        self.set(ACC, empty, FEATURE, anim, 0.0, now);

        let dur = if anim {
            duration.filter(|d| !d.is_zero()).unwrap_or(ms(180.0))
        } else {
            Duration::ZERO
        };
        let scale = if sleepy { 0.45 } else { 1.0 };
        for (eye, offset) in [(LEFT, MINI_LEFT), (RIGHT, MINI_RIGHT)] {
            for (v, to) in [
                (Value::PoseX, offset.0),
                (Value::PoseY, offset.1),
                (Value::PoseScale, scale),
            ] {
                self.anim.to(key(eye, v), to, dur, Ease::Accelerate, now);
            }
        }
        self.busy_until = Some(now + dur + ms(300.0));
    }

    /// One short movement of the companion's idle life; false when the face is busy or movement is reduced.
    pub fn play_life(&mut self, movement: LifeMove, reduced: bool, now: Instant) -> bool {
        if reduced || self.busy_until.is_some_and(|until| now < until) {
            return false;
        }
        let soft = Ease::Decelerate;
        let linear = Ease::Linear;
        let length = match movement {
            LifeMove::Blink | LifeMove::DoubleBlink => {
                let mut frames = vec![(0.0, 1.0), (70.0, 0.1), (140.0, 1.0)];
                if movement == LifeMove::DoubleBlink {
                    frames.extend([(260.0, 1.0), (330.0, 0.1), (400.0, 1.0)]);
                }
                for eye in EYES {
                    self.keys(eye, Value::MicroScaleY, &frames, linear, now);
                }
                frames.last().map_or(0.0, |f| f.0)
            }
            LifeMove::GlanceLeft | LifeMove::GlanceRight => {
                let dx = if movement == LifeMove::GlanceLeft {
                    -3.0
                } else {
                    3.0
                };
                for eye in EYES {
                    let frames = [(0.0, 0.0), (180.0, dx), (880.0, dx), (1100.0, 0.0)];
                    self.keys(eye, Value::MicroX, &frames, soft, now);
                }
                1100.0
            }
            LifeMove::Breathe => {
                for part in 0..self.parts.len() {
                    // The Sleepy zZ keeps the place it drifted to.
                    let y = self.anim.value(key(part, Value::MicroY));
                    let frames = [(0.0, y), (500.0, y + 1.2), (1000.0, y)];
                    self.keys(part, Value::MicroY, &frames, soft, now);
                }
                1000.0
            }
            LifeMove::Squish => {
                for eye in EYES {
                    self.keys(
                        eye,
                        Value::MicroScaleY,
                        &[(0.0, 1.0), (120.0, 0.8), (300.0, 1.0)],
                        soft,
                        now,
                    );
                    self.keys(
                        eye,
                        Value::MicroScaleX,
                        &[(0.0, 1.0), (120.0, 1.08), (300.0, 1.0)],
                        soft,
                        now,
                    );
                }
                let frames = [(0.0, 1.0), (120.0, 1.1), (300.0, 1.0)];
                self.keys(MOUTH_PART, Value::MicroScaleY, &frames, soft, now);
                300.0
            }
            LifeMove::MouthTwitch => {
                for (v, frames) in [
                    (
                        Value::MicroScaleX,
                        [(0.0, 1.0), (110.0, 1.12), (260.0, 1.0)],
                    ),
                    (
                        Value::MicroScaleY,
                        [(0.0, 1.0), (110.0, 0.88), (260.0, 1.0)],
                    ),
                    (Value::MicroX, [(0.0, 0.0), (110.0, 1.5), (260.0, 0.0)]),
                ] {
                    self.keys(MOUTH_PART, v, &frames, soft, now);
                }
                260.0
            }
            LifeMove::AccessoryWiggle => {
                let frames = [(0.0, 0.0), (140.0, -8.0), (320.0, 6.0), (500.0, 0.0)];
                self.keys(ACC, Value::MicroRotate, &frames, soft, now);
                500.0
            }
        };
        self.busy_until = Some(now + ms(length + 50.0));
        true
    }

    fn keys(&mut self, part: usize, v: Value, frames: &[(f64, f64)], ease: Ease, now: Instant) {
        self.anim.keys(key(part, v), frames, ease, now);
    }

    fn play_micros(&mut self, r: Reaction, start: f64, now: Instant) {
        use Reaction::*;
        let ease = Ease::Decelerate;
        if matches!(r, Neutral | Happy | Curious) {
            let b = start + 400.0;
            let frames = [
                (0.0, 1.0),
                (b, 1.0),
                (b + 70.0, 0.1),
                (b + 140.0, 1.0),
                (b + 1600.0, 1.0),
                (b + 1670.0, 0.1),
                (b + 1740.0, 1.0),
            ];
            for eye in EYES {
                self.keys(eye, Value::MicroScaleY, &frames, Ease::Linear, now);
            }
        }
        if r == Love {
            let frames = [
                (0.0, 1.0),
                (start, 1.0),
                (start + 150.0, 1.15),
                (start + 300.0, 1.0),
                (start + 450.0, 1.15),
                (start + 600.0, 1.0),
            ];
            for eye in EYES {
                self.keys(eye, Value::MicroScaleX, &frames, ease, now);
                self.keys(eye, Value::MicroScaleY, &frames, ease, now);
            }
        }
        if matches!(r, Happy | Wink | Love | Excited) {
            let frames = [
                (0.0, 1.0),
                (start - 60.0, 0.6),
                (start + 70.0, 1.1),
                (start + 140.0, 1.0),
            ];
            self.keys(MOUTH_PART, Value::MicroScaleY, &frames, ease, now);
        }
        if matches!(r, Laughing | Excited) {
            let frames = [
                (0.0, 0.0),
                (start, 0.0),
                (start + 120.0, -2.0),
                (start + 240.0, 0.0),
                (start + 360.0, -2.0),
                (start + 480.0, 0.0),
            ];
            for eye in EYES {
                self.keys(eye, Value::MicroY, &frames, ease, now);
            }
        }
        if r == Curious {
            let frames = [
                (0.0, 0.0),
                (start, 0.0),
                (start + 200.0, -3.0),
                (start + 400.0, 3.0),
                (start + 600.0, 0.0),
            ];
            for eye in EYES {
                self.keys(eye, Value::MicroX, &frames, ease, now);
            }
        }
        if r == Sad {
            let mut frames = vec![(0.0, 0.0), (start, 0.0)];
            for i in 1..=6 {
                let side = if i % 2 == 1 { 3.0 } else { -3.0 };
                frames.push((start + 40.0 * f64::from(i), side));
            }
            frames.push((start + 280.0, 0.0));
            self.anim.keys(SHAKE, &frames, Ease::Linear, now);
        }
        if *self.faces.get(r).accessory != *self.faces.empty {
            // The accessory pops 0 -> 1.15 -> 1 with a small turn; Excited and Focused sparkles then twinkle twice.
            let a = start;
            let mut frames = vec![(0.0, 0.0), (a, 0.0), (a + 130.0, 1.15), (a + 200.0, 1.0)];
            if matches!(r, Excited | Focused) {
                frames.extend([
                    (a + 350.0, 0.7),
                    (a + 500.0, 1.0),
                    (a + 650.0, 0.7),
                    (a + 800.0, 1.0),
                ]);
            }
            self.keys(ACC, Value::MicroScaleX, &frames, ease, now);
            self.keys(ACC, Value::MicroScaleY, &frames, ease, now);
            let turn = [(0.0, -10.0), (a, -10.0), (a + 200.0, 0.0)];
            self.keys(ACC, Value::MicroRotate, &turn, ease, now);
        }
        if r == Sleepy {
            // The zZ drifts up and fades a little, once, and stays there.
            let drift = [(0.0, 0.0), (start + 200.0, 0.0), (start + 1400.0, -4.0)];
            self.keys(ACC, Value::MicroY, &drift, ease, now);
            let dim = [(0.0, 1.0), (start + 200.0, 1.0), (start + 1400.0, 0.55)];
            self.keys(ACC, Value::Opacity, &dim, ease, now);
        }
    }

    /// Every small value back to rest, or the next face starts crooked.
    fn stop_micros(&mut self) {
        for part in 0..self.parts.len() {
            for (v, rest) in [
                (Value::MicroScaleX, 1.0),
                (Value::MicroScaleY, 1.0),
                (Value::MicroRotate, 0.0),
                (Value::MicroX, 0.0),
                (Value::MicroY, 0.0),
                (Value::Opacity, 1.0),
            ] {
                self.anim.stop(key(part, v), rest);
            }
        }
        self.anim.stop(SHAKE, 0.0);
    }

    /// Shows `shape` on a part: the old one shrinks away and then the new one grows in.
    fn set(
        &mut self,
        index: usize,
        shape: Shape,
        colour: Color,
        animate: bool,
        delay: f64,
        now: Instant,
    ) {
        let part = &mut self.parts[index];
        let outgoing = part.current;
        if part.slots[outgoing].0 == shape && part.slots[outgoing].1 == colour {
            return;
        }
        let incoming = 1 - outgoing;
        part.current = incoming;
        part.slots[incoming] = (shape, colour);
        let (out_opacity, out_scale) = slot_keys(index, outgoing);
        let (in_opacity, in_scale) = slot_keys(index, incoming);
        if !animate {
            self.anim.stop(out_opacity, 0.0);
            self.anim.stop(out_scale, 1.0);
            self.anim.stop(in_opacity, 1.0);
            self.anim.stop(in_scale, 1.0);
            return;
        }
        let out_end = delay + 80.0;
        let in_end = out_end + 120.0;
        let ease = Ease::Decelerate;
        let from = self.anim.value(out_opacity);
        let size = self.anim.value(out_scale);
        self.anim.keys(
            out_opacity,
            &[(0.0, from), (delay, from), (out_end, 0.0)],
            ease,
            now,
        );
        self.anim.keys(
            out_scale,
            &[(0.0, size), (delay, size), (out_end, 0.6)],
            ease,
            now,
        );
        self.anim.keys(
            in_opacity,
            &[(0.0, 0.0), (out_end, 0.0), (in_end, 1.0)],
            ease,
            now,
        );
        self.anim.keys(
            in_scale,
            &[(0.0, 0.6), (out_end, 0.6), (in_end, 1.0)],
            ease,
            now,
        );
    }

    /// Draws the rig; `place` takes its 240 x 64 grid to the window, `opacity` is the island's face layer.
    pub fn draw(&self, canvas: &mut Canvas<'_>, place: Transform2D, opacity: f32) {
        if opacity <= 0.0 {
            return;
        }
        let shake = self.anim.value(SHAKE) as f32;
        let value = |k| self.anim.value(k) as f32;
        for (index, part) in self.parts.iter().enumerate() {
            let c = part.centre;
            let drop = if part.accessory { ACCESSORY_DROP } else { 0.0 };
            let chain = scale_about(
                value(key(index, Value::MicroScaleX)),
                value(key(index, Value::MicroScaleY)),
                c,
            )
            .then(rotate_about(value(key(index, Value::MicroRotate)), c))
            .then(Transform2D::translate(
                value(key(index, Value::MicroX)),
                value(key(index, Value::MicroY)),
            ))
            .then(scale_about(
                value(key(index, Value::PoseScale)),
                value(key(index, Value::PoseScale)),
                c,
            ))
            .then(Transform2D::translate(
                value(key(index, Value::PoseX)) + shake,
                value(key(index, Value::PoseY)) + drop,
            ))
            .then(place);
            let part_opacity = opacity * value(key(index, Value::Opacity));
            if part_opacity <= 0.0 {
                continue;
            }
            let bounds = around(c);
            // As WPF: the part fades as one finished picture, and each slot inside it the same way.
            canvas.with_transform(chain, |canvas| {
                canvas.with_opacity_layer(part_opacity, bounds, |canvas| {
                    for slot in 0..2 {
                        let (opacity_key, scale_key) = slot_keys(index, slot);
                        let alpha = value(opacity_key);
                        let (shape, colour) = &part.slots[slot];
                        if alpha <= 0.0 || **shape == *self.faces.empty {
                            continue;
                        }
                        let size = value(scale_key);
                        canvas.with_transform(scale_about(size, size, c), |canvas| {
                            canvas.with_opacity_layer(alpha, bounds, |canvas| {
                                draw_shape(canvas, shape, *colour, part.accessory);
                            });
                        });
                    }
                });
            });
        }
    }
}

/// The bounds of a part's layers: every shape with its glow fits. Direct2D blends all of a layer, drawn on or not.
fn around((x, y): (f32, f32)) -> Rect {
    Rect::new(x - 32.0, y - 32.0, x + 32.0, y + 32.0)
}

/// The glow is two wide, faint lines behind the part, not a blur.
fn draw_shape(canvas: &mut Canvas<'_>, shape: &PartShape, colour: Color, accessory: bool) {
    let (under_line, under_fill, face) = if accessory {
        (8.0, 4.0, 3.5)
    } else {
        (10.0, 5.0, 5.0)
    };
    let under = if accessory {
        ACCESSORY_OUTLINE
    } else if colour == FEATURE {
        GLOW
    } else {
        colour
    };
    let faint = if accessory { 1.0 } else { 0.28 };
    let solid = Brush::Solid(colour);
    if let Some(path) = &shape.stroke {
        canvas.stroke_path(
            path,
            &Brush::Solid(under.with_alpha(faint)),
            under_line,
            true,
        );
    }
    if let Some(path) = &shape.fill {
        canvas.fill_swollen_path(path, under.with_alpha(faint), under_fill);
    }
    if let Some(path) = &shape.stroke {
        canvas.stroke_path(path, &solid, face, true);
    }
    if let Some(path) = &shape.fill {
        canvas.fill_path(path, &solid);
    }
    if let Some(path) = &shape.dark {
        canvas.fill_path(path, &Brush::Solid(NOTCH));
    }
}

fn scale_about(sx: f32, sy: f32, c: (f32, f32)) -> Transform2D {
    Transform2D::translate(-c.0, -c.1)
        .then(Transform2D::scale(sx, sy))
        .then(Transform2D::translate(c.0, c.1))
}

fn rotate_about(degrees: f32, c: (f32, f32)) -> Transform2D {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn = Transform2D {
        m11: cos,
        m12: sin,
        m21: -sin,
        m22: cos,
        tx: 0.0,
        ty: 0.0,
    };
    Transform2D::translate(-c.0, -c.1)
        .then(turn)
        .then(Transform2D::translate(c.0, c.1))
}

fn ms(value: f64) -> Duration {
    Duration::from_secs_f64(value.max(0.0) / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ti_ui::graphics::OffscreenSurface;

    /// The rig drawn three times as large; returns how many pixels show something.
    fn drawn(rig: &FaceRig) -> usize {
        let mut surface = OffscreenSurface::new(720, 192).unwrap();
        surface
            .paint(96, |c| rig.draw(c, Transform2D::scale(3.0, 3.0), 1.0))
            .unwrap();
        surface
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 0)
            .count()
    }

    #[test]
    fn all_twelve_faces_and_both_small_ones_draw() {
        let now = Instant::now();
        for r in Reaction::ALL {
            let mut rig = FaceRig::new();
            rig.show(r, false, None, false, now);
            assert!(drawn(&rig) > 500, "{r:?}: {}", drawn(&rig));
            for shape in [
                &rig.faces.get(r).left,
                &rig.faces.get(r).right,
                &rig.faces.get(r).mouth,
                &rig.faces.get(r).accessory,
            ] {
                for path in [&shape.stroke, &shape.fill, &shape.dark]
                    .into_iter()
                    .flatten()
                {
                    assert!(
                        !path.commands().is_empty(),
                        "{r:?} has a path that did not parse"
                    );
                }
            }
        }
        for sleepy in [false, true] {
            let mut rig = FaceRig::new();
            rig.show_mini(sleepy, false, None, false, now);
            assert!(rig.is_mini() && drawn(&rig) > 50);
        }
    }

    #[test]
    fn the_glow_in_one_shape_looks_like_a_faded_layer() {
        let faces = Expressions::new();
        let mut shapes = vec![(&faces.dot_left, LEFT_EYE)];
        for r in Reaction::ALL {
            let e = faces.get(r);
            shapes.extend([(&e.left, LEFT_EYE), (&e.accessory, ACCESSORY)]);
        }
        for (shape, centre) in shapes {
            let Some(path) = &shape.fill else { continue };
            let picture = |layer: bool| {
                let mut surface = OffscreenSurface::new(300, 80).unwrap();
                surface
                    .paint(120, |c| {
                        if layer {
                            c.with_opacity_layer(0.28, around(centre), |c| {
                                c.fill_path(path, &Brush::Solid(GLOW));
                                c.stroke_path(path, &Brush::Solid(GLOW), 5.0, true);
                            });
                        } else {
                            c.fill_swollen_path(path, GLOW.with_alpha(0.28), 5.0);
                        }
                    })
                    .unwrap();
                surface.pixels().to_vec()
            };
            let (old, new) = (picture(true), picture(false));
            // Only the rim differs. Direct2D draws a line with corners that cost a small dot 5 % of its area; the kept
            // shape is as large as it should be.
            let sum = |v: &[u8]| v.iter().map(|b| u64::from(*b)).sum::<u64>();
            let off: u64 = old
                .iter()
                .zip(&new)
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            assert!(
                off * 100 < sum(&old) * 6,
                "{off} of {}: {shape:?}",
                sum(&old)
            );
            let worst = old.iter().zip(&new).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(worst <= Some(32), "{worst:?} of 255: {shape:?}");
        }
    }

    #[test]
    fn a_move_nobody_can_see_needs_no_picture() {
        let start = Instant::now();
        let mut rig = FaceRig::new();
        rig.show_mini(false, false, None, false, start);
        rig.tick(start + ms(10.0));
        assert!(rig.take_changed());
        let later = start + ms(1000.0);
        assert!(rig.play_life(LifeMove::MouthTwitch, false, later));
        rig.tick(later + ms(100.0));
        assert!(!rig.take_changed(), "the small island has no mouth");
        let later = later + ms(1000.0);
        assert!(rig.play_life(LifeMove::GlanceLeft, false, later));
        rig.tick(later + ms(100.0));
        assert!(rig.take_changed(), "the eyes move");
        rig.tick(later + ms(300.0));
        rig.take_changed();
        rig.tick(later + ms(500.0));
        assert!(!rig.take_changed(), "the eyes rest at the side");
    }

    #[test]
    fn every_shape_fits_in_the_bounds_of_its_layers() {
        let faces = Expressions::new();
        let everywhere = Rect::new(-512.0, -512.0, 1024.0, 1024.0);
        let picture = |shape: &PartShape, accessory, bounds| {
            let mut surface = OffscreenSurface::new(800, 320).unwrap();
            // Moved in, so that what sticks out of the grid counts too.
            let place = Transform2D::translate(80.0, 48.0).then(Transform2D::scale(2.0, 2.0));
            surface
                .paint(96, |c| {
                    c.with_transform(place, |c| {
                        c.with_opacity_layer(0.5, bounds, |c| {
                            draw_shape(c, shape, FEATURE, accessory);
                        });
                    });
                })
                .unwrap();
            surface.pixels().to_vec()
        };
        let mut shapes = vec![(&faces.dot_left, LEFT_EYE), (&faces.dot_right, RIGHT_EYE)];
        for r in Reaction::ALL {
            let e = faces.get(r);
            shapes.extend([(&e.left, LEFT_EYE), (&e.right, RIGHT_EYE)]);
            shapes.extend([(&e.mouth, MOUTH), (&e.accessory, ACCESSORY)]);
        }
        for (shape, centre) in shapes {
            let accessory = centre == ACCESSORY;
            let same =
                picture(shape, accessory, around(centre)) == picture(shape, accessory, everywhere);
            assert!(same, "cut off: {shape:?}");
        }
    }

    #[test]
    fn the_middle_of_a_change_draws_and_ends_on_the_new_face() {
        let start = Instant::now();
        let mut rig = FaceRig::new();
        rig.show_mini(false, false, None, false, start);
        rig.show(Reaction::Excited, true, None, false, start);
        rig.tick(start + ms(150.0));
        assert!(rig.needs_frames() && drawn(&rig) > 100);
        rig.tick(start + ms(5000.0));
        assert!(!rig.needs_frames());
        let mut still = FaceRig::new();
        still.show(Reaction::Excited, false, None, false, start);
        assert_eq!(drawn(&rig), drawn(&still));
    }

    #[test]
    fn a_busy_or_still_face_has_no_life_moves() {
        let start = Instant::now();
        let mut rig = FaceRig::new();
        assert!(!rig.play_life(LifeMove::Blink, true, start));
        rig.show(Reaction::Neutral, true, None, false, start);
        assert!(!rig.play_life(LifeMove::Blink, false, start + ms(1000.0)));
        assert!(rig.play_life(LifeMove::Squish, false, start + ms(3000.0)));
        assert!(!rig.play_life(LifeMove::Blink, false, start + ms(3100.0)));
        assert!(rig.play_life(LifeMove::AccessoryWiggle, false, start + ms(3400.0)));
    }
}
