//! `Controls/IslandHost.cs`: the island's shape for each state and edge, the moves between them, and its drawing.
//! All numbers are DIPs inside the window, whose size is the "host" size.

use std::time::{Duration, Instant};

use ti_ui::anim::{Animator, Ease};
use ti_ui::graphics::{Brush, Canvas, GradientStop, Rect, Transform2D};
use ti_ui::theme::{Theme, mascot, rgb};

use super::shadow::{Shadow, ShadowShape};

pub const HOST_WIDTH: f64 = 452.0;
/// The mini, reaction and info states are drawn at this size of their design.
pub const COMPACT_SCALE: f64 = 0.8;
/// Corner radius of a compact island that lies against the top or bottom edge, as a part of its height.
const FLUSH_RADIUS: f64 = 0.3;
const PANEL_RADIUS: f64 = 24.0;

const MORPH: u32 = 1;
const SHADOW: u32 = 2;
const PULSE_SCALE: u32 = 3;
const PULSE_OPACITY: u32 = 4;
const ALERT: u32 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandState {
    #[default]
    Mini,
    Reaction,
    Info,
    Panel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandEdge {
    None,
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

/// Everything that changes during a move: size, corner radius, centre, and how much of each layer shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub w: f64,
    pub h: f64,
    pub r: f64,
    pub cx: f64,
    pub body: f64,
    pub panel_body: f64,
    pub gloss: f64,
    pub outline: f64,
    pub glow: f64,
    pub face: f64,
    pub info: f64,
    pub panel: f64,
}

/// Where the content of the island goes.
#[derive(Clone, Copy, Debug)]
pub struct Content {
    /// The island's shape, to clip to.
    pub clip: Rect,
    pub radius: f32,
    /// Move of the face and the info content from the middle of the window.
    pub shift_x: f32,
    pub shift_y: f32,
    pub face: f32,
    pub info: f32,
    pub panel: f32,
    /// The panel slides up as it appears.
    pub panel_slide: f32,
}

pub struct IslandHost {
    anim: Animator,
    from: Look,
    to: Look,
    now: Look,
    requested: (f64, f64),
    state: IslandState,
    animating: bool,
    from_panel: bool,
    to_panel: bool,
    host_w: f64,
    host_h: f64,
    edge: IslandEdge,
    bottom_anchored: bool,
    compact_centre: f64,
    content_anchor: f64,
    panel_opacity: f64,
    mascot_look: bool,
    hover: bool,
    pulse: Option<(Rect, f32)>,
    alert: Option<bool>,
    shadow: Shadow,
    shadow_shown: bool,
}

impl Default for IslandHost {
    fn default() -> Self {
        Self::new()
    }
}

impl IslandHost {
    pub fn new() -> Self {
        let mut host = Self {
            anim: Animator::new(),
            from: Look::default(),
            to: Look::default(),
            now: Look::default(),
            requested: (120.0, 32.0),
            state: IslandState::Mini,
            animating: false,
            from_panel: false,
            to_panel: false,
            host_w: HOST_WIDTH,
            host_h: 64.0,
            edge: IslandEdge::Top,
            bottom_anchored: false,
            compact_centre: HOST_WIDTH / 2.0,
            content_anchor: HOST_WIDTH / 2.0,
            panel_opacity: 0.94,
            mascot_look: true,
            hover: false,
            pulse: None,
            alert: None,
            shadow: Shadow::default(),
            shadow_shown: false,
        };
        host.now = host.target(IslandState::Mini, 120.0, 32.0);
        host.to = host.now;
        host
    }

    /// The size last asked for.
    pub fn requested(&self) -> (f64, f64) {
        self.requested
    }

    pub fn state(&self) -> IslandState {
        self.state
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    /// Whether the frame timer is needed.
    pub fn needs_frames(&self) -> bool {
        self.anim.is_active()
    }

    /// Whether anything animated has changed since the last time this was asked.
    pub fn take_changed(&mut self) -> bool {
        !self.anim.take_changed().is_empty()
    }

    pub fn look(&self) -> Look {
        self.now
    }

    pub fn host_size(&self) -> (f64, f64) {
        (self.host_w, self.host_h)
    }

    pub fn set_host_width(&mut self, width: f64) {
        if (width - self.host_w).abs() >= 0.5 {
            self.host_w = width;
        }
    }

    pub fn set_host_height(&mut self, height: f64) {
        if (height - self.host_h).abs() >= 0.5 {
            self.host_h = height;
        }
    }

    pub fn set_edge(&mut self, edge: IslandEdge) {
        if self.edge != edge {
            self.edge = edge;
            self.settle();
        }
    }

    pub fn set_bottom_anchored(&mut self, value: bool) {
        if self.bottom_anchored != value {
            self.bottom_anchored = value;
            self.settle();
        }
    }

    pub fn set_compact_centre(&mut self, value: f64) {
        if (self.compact_centre - value).abs() >= 0.01 {
            self.compact_centre = value;
            self.settle();
        }
    }

    pub fn set_panel_opacity(&mut self, value: f64) {
        self.panel_opacity = value;
        if self.state == IslandState::Panel && !self.animating {
            self.snap();
        }
    }

    pub fn set_mascot_look(&mut self, on: bool) {
        self.mascot_look = on;
        if !self.animating {
            self.snap();
        }
    }

    pub fn set_hover(&mut self, hover: bool) {
        self.hover = hover;
    }

    /// The island on screen.
    pub fn island_rect(&self) -> Rect {
        let cx = if self.state == IslandState::Panel {
            self.host_w / 2.0
        } else {
            self.compact_centre_for(self.now.w)
        };
        let y = if self.bottom_anchored {
            self.host_h - self.now.h
        } else {
            0.0
        };
        rect(cx - self.now.w / 2.0, y, self.now.w, self.now.h)
    }

    /// Moves to `state` with the design size `width` x `height`. A move that was running ends where it is and the new
    /// one starts from there; only the newest one is reported by [`IslandHost::tick`].
    pub fn animate_to(
        &mut self,
        state: IslandState,
        width: f64,
        height: f64,
        duration: Duration,
        ease: Ease,
        now: Instant,
    ) {
        if self.anim.is_active() {
            self.follow(self.anim.value(MORPH));
        }
        let snapshot = self.now;
        self.from_panel = self.state == IslandState::Panel;
        self.to_panel = state == IslandState::Panel;
        if self.to_panel {
            self.content_anchor = self.compact_centre_for(snapshot.w);
        }
        self.state = state;
        self.requested = (width, height);
        self.from = snapshot;
        self.to = self.target(state, width, height);
        self.anim.stop(MORPH, 0.0);
        if duration.is_zero() {
            self.animating = false;
            self.now = self.to;
            return;
        }
        self.animating = true;
        self.anim.to(MORPH, 1.0, duration, ease, now);
    }

    /// One frame. True when the move that was asked for last has just ended.
    pub fn tick(&mut self, now: Instant) -> bool {
        let finished = self.anim.tick(now);
        if finished.contains(&PULSE_OPACITY) {
            self.pulse = None;
        }
        if !self.animating {
            return false;
        }
        if finished.contains(&MORPH) {
            self.animating = false;
            self.now = self.to;
            return true;
        }
        self.follow(self.anim.value(MORPH));
        false
    }

    fn follow(&mut self, p: f64) {
        if !self.animating {
            return;
        }
        // The background colour changes over the first half of the way to the panel (and the last half back).
        let c = if self.to_panel {
            (p / 0.5).clamp(0.0, 1.0)
        } else if self.from_panel {
            ((p - 0.5) / 0.5).clamp(0.0, 1.0)
        } else {
            p
        };
        let (f, t) = (self.from, self.to);
        self.now = Look {
            w: lerp(f.w, t.w, p),
            h: lerp(f.h, t.h, p),
            r: lerp(f.r, t.r, p),
            cx: lerp(f.cx, t.cx, p),
            body: lerp(f.body, t.body, c),
            panel_body: lerp(f.panel_body, t.panel_body, c),
            gloss: lerp(f.gloss, t.gloss, c),
            outline: lerp(f.outline, t.outline, p),
            glow: lerp(f.glow, t.glow, c),
            face: fade(f.face, t.face, p),
            info: fade(f.info, t.info, p),
            panel: fade(f.panel, t.panel, p),
        };
    }

    fn settle(&mut self) {
        if !self.animating {
            self.snap();
        }
    }

    fn snap(&mut self) {
        let (w, h) = self.requested;
        self.animate_to(
            self.state,
            w,
            h,
            Duration::ZERO,
            Ease::Linear,
            Instant::now(),
        );
    }

    /// Where a move to `state` ends.
    pub fn target(&self, state: IslandState, mut w: f64, mut h: f64) -> Look {
        let m = if self.mascot_look { 1.0 } else { 0.0 };
        let panel = state == IslandState::Panel;
        if !panel {
            w *= COMPACT_SCALE;
            h *= COMPACT_SCALE;
        }
        let r = if panel {
            PANEL_RADIUS
        } else if matches!(
            self.effective_edge(state),
            IslandEdge::Top | IslandEdge::Bottom
        ) {
            h * FLUSH_RADIUS
        } else {
            h / 2.0
        };
        let cx = if panel {
            self.host_w / 2.0
        } else {
            self.compact_centre_for(w)
        };
        let compact = Look {
            w,
            h,
            r,
            cx,
            body: 1.0,
            panel_body: 0.0,
            gloss: m,
            outline: m,
            glow: m,
            face: 1.0,
            info: 0.0,
            panel: 0.0,
        };
        match state {
            IslandState::Mini | IslandState::Reaction => compact,
            IslandState::Info => Look {
                face: 0.0,
                info: 1.0,
                ..compact
            },
            IslandState::Panel => Look {
                body: 0.0,
                panel_body: self.panel_opacity,
                gloss: 0.0,
                outline: if self.mascot_look { 0.4 } else { 1.0 },
                glow: 0.0,
                face: 0.0,
                panel: 1.0,
                ..compact
            },
        }
    }

    fn effective_edge(&self, state: IslandState) -> IslandEdge {
        match self.edge {
            IslandEdge::Top if self.bottom_anchored => IslandEdge::None,
            IslandEdge::Bottom if !self.bottom_anchored => IslandEdge::None,
            IslandEdge::Left | IslandEdge::Right if state == IslandState::Panel => IslandEdge::None,
            edge => edge,
        }
    }

    fn compact_centre_for(&self, width: f64) -> f64 {
        match self.edge {
            IslandEdge::Left => width / 2.0,
            IslandEdge::Right => self.host_w - width / 2.0,
            _ => self.compact_centre,
        }
    }

    /// The rounded shape. The flat side is made by letting it stick out of the window by its radius.
    pub fn shape(&self) -> (Rect, f32) {
        let l = self.now;
        let x = l.cx - l.w / 2.0;
        let y = if self.bottom_anchored {
            self.host_h - l.h
        } else {
            0.0
        };
        let [left, up, right, down] = sticking_out(self.effective_edge(self.state), l.r);
        (
            rect(x - left, y - up, l.w + left + right, l.h + up + down),
            l.r as f32,
        )
    }

    pub fn content(&self) -> Content {
        let l = self.now;
        let (clip, radius) = self.shape();
        let anchor = if self.state == IslandState::Panel {
            self.content_anchor
        } else {
            self.compact_centre_for(l.w)
        };
        Content {
            clip,
            radius,
            shift_x: (anchor - self.host_w / 2.0) as f32,
            shift_y: if self.bottom_anchored {
                (self.host_h - l.h) as f32
            } else {
                0.0
            },
            face: l.face as f32,
            info: l.info as f32,
            panel: l.panel as f32,
            panel_slide: (6.0 * (1.0 - l.panel)) as f32,
        }
    }

    /// Where the panel's top left corner is, for a panel this high.
    pub fn panel_origin(&self, height: f32) -> (f32, f32) {
        let x = (self.host_w as f32 - crate::panel::WIDTH) / 2.0;
        let y = if self.bottom_anchored {
            self.host_h as f32 - height
        } else {
            0.0
        };
        (x, y)
    }

    /// The soft shadow of the panel; it is only drawn while the panel stands still.
    pub fn show_shadow(&mut self, show: bool, fade: Duration, now: Instant) {
        if !show || self.state != IslandState::Panel {
            self.anim.stop(SHADOW, 0.0);
            self.shadow_shown = false;
            self.shadow.release();
            return;
        }
        self.shadow_shown = true;
        self.anim.to(SHADOW, 1.0, fade, Ease::Linear, now);
    }

    fn shadow_shape(&self) -> ShadowShape {
        let t = self.to;
        let x = (self.host_w - t.w) / 2.0;
        let y = if self.bottom_anchored {
            self.host_h - t.h
        } else {
            0.0
        };
        let edge = self.effective_edge(self.state);
        let [left, up, right, down] = sticking_out(edge, PANEL_RADIUS);
        let round = PANEL_RADIUS as f32;
        // Top left, top right, bottom right, bottom left.
        let corners = match edge {
            IslandEdge::Top => [0.0, 0.0, round, round],
            IslandEdge::Bottom => [round, round, 0.0, 0.0],
            _ => [round; 4],
        };
        ShadowShape {
            window: (self.host_w as f32, self.host_h as f32),
            body: rect(x, y, t.w, t.h),
            corners,
            cut: rect(x - left, y - up, t.w + left + right, t.h + up + down),
            cut_radius: round,
        }
    }

    /// Rings that grow from the island and fade, for a reminder.
    pub fn pulse(&mut self, cycle: Duration, cycles: u32, now: Instant) {
        if self.pulse.is_some() {
            return;
        }
        self.pulse = Some(self.shape());
        let ms = cycle.as_secs_f64() * 1000.0;
        let (mut grow, mut fade) = (Vec::new(), Vec::new());
        for i in 0..cycles {
            let (start, end) = (f64::from(i) * ms, f64::from(i + 1) * ms - 1.0);
            grow.extend([(start, 1.0), (end, 1.12)]);
            fade.extend([(start, 1.0), (end, 0.0)]);
        }
        grow.push((f64::from(cycles) * ms, 1.12));
        fade.push((f64::from(cycles) * ms, 0.0));
        self.anim.keys(PULSE_SCALE, &grow, Ease::Decelerate, now);
        self.anim.keys(PULSE_OPACITY, &fade, Ease::Linear, now);
    }

    pub fn start_alert_border(&mut self, blink: bool, now: Instant) {
        self.alert = Some(blink);
        self.anim.stop(ALERT, 1.0);
        if blink {
            self.anim.repeat(
                ALERT,
                1.0,
                0.12,
                Duration::from_millis(450),
                Ease::SineInOut,
                now,
            );
        }
    }

    pub fn has_alert_border(&self) -> bool {
        self.alert.is_some()
    }

    pub fn alert_border_opacity(&self) -> f64 {
        match self.alert {
            Some(_) => self.anim.value_or(ALERT, 1.0),
            None => 0.0,
        }
    }

    pub fn stop_alert_border(&mut self) {
        self.alert = None;
        self.anim.stop(ALERT, 1.0);
    }

    /// Draws glow, shadow, body, panel body, gloss, the content (clipped), outline, what lies on top (the face, which
    /// nothing clips), pulse and alert border.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas<'_>,
        theme: &Theme,
        content: impl FnOnce(&mut Canvas<'_>, Content),
        on_top: impl FnOnce(&mut Canvas<'_>, Content),
    ) {
        let l = self.now;
        let (geo, radius) = self.shape();
        let window = Rect::new(0.0, 0.0, self.host_w as f32, self.host_h as f32);
        let k = COMPACT_SCALE as f32;

        if l.glow > 0.0 {
            let colour = mascot::GLOW_RING.with_alpha((l.glow * 0.22) as f32);
            canvas.draw_rounded_rect(geo, radius, colour, 7.0 * k);
        }
        if self.shadow_shown && !self.animating {
            let shape = self.shadow_shape();
            let opacity = self.anim.value(SHADOW) as f32;
            self.shadow
                .draw(canvas, &shape, theme.shadow_opacity, opacity);
        }
        if l.body > 0.0 {
            if self.mascot_look {
                let stops = gradient(mascot::BODY, l.body);
                let brush = Brush::LinearGradient {
                    start: (geo.left, geo.top),
                    end: (geo.left, geo.bottom),
                    stops: &stops,
                };
                canvas.fill_rounded_rect_brush(geo, radius, &brush);
            } else {
                let colour = if self.hover {
                    theme.pill_hover
                } else {
                    theme.pill
                };
                canvas.fill_rounded_rect(geo, radius, colour.with_alpha(l.body as f32));
            }
        }
        if l.panel_body > 0.0 {
            canvas.fill_rounded_rect(geo, radius, theme.surface.with_alpha(l.panel_body as f32));
        }
        if l.gloss > 0.0 {
            // The gloss shows in the compact states only, so it uses their scale.
            let x = (l.cx - l.w / 2.0) as f32;
            let y = if self.bottom_anchored {
                (self.host_h - l.h) as f32
            } else {
                0.0
            };
            let height = (20.0 * k).min(l.h as f32 * 0.36);
            let gloss = Rect::from_xywh(
                x + 10.0 * k,
                y + 4.0 * k,
                (l.w as f32 - 20.0 * k).max(0.0),
                height,
            );
            let colour = mascot::GLOSS.with_alpha(mascot::GLOSS.a * l.gloss as f32);
            canvas.fill_rounded_rect(gloss, height / 2.0, colour);
        }

        let parts = self.content();
        if parts.info > 0.0 || parts.panel > 0.0 {
            canvas.with_rounded_clip(parts.clip, parts.radius, |c| content(c, parts));
        }

        if l.outline > 0.0 {
            if self.mascot_look {
                let stops = gradient(mascot::OUTLINE, l.outline);
                let brush = Brush::LinearGradient {
                    start: (geo.left, geo.top),
                    end: (geo.right, geo.bottom),
                    stops: &stops,
                };
                canvas.draw_rounded_rect_brush(geo, radius, &brush, 2.0 * k);
            } else {
                let colour = theme.stroke.with_alpha(theme.stroke.a * l.outline as f32);
                canvas.draw_rounded_rect(geo, radius, colour, 1.0);
            }
        }
        on_top(canvas, parts);
        if let Some((ring, ring_radius)) = self.pulse {
            let island = self.island_rect();
            let scale = self.anim.value_or(PULSE_SCALE, 1.0) as f32;
            let (cx, cy) = (
                (island.left + island.right) / 2.0,
                (island.top + island.bottom) / 2.0,
            );
            let about = Transform2D::translate(-cx, -cy)
                .then(Transform2D::scale(scale, scale))
                .then(Transform2D::translate(cx, cy));
            let colour = theme
                .accent
                .with_alpha(self.anim.value(PULSE_OPACITY) as f32);
            canvas.with_transform(about, |c| {
                c.draw_rounded_rect(ring, ring_radius, colour, 2.0);
            });
        }
        if self.alert.is_some() {
            let opacity = self.alert_border_opacity() as f32;
            let red = rgb(0xFF, 0x3B, 0x30);
            canvas.with_opacity_layer(opacity, window, |c| {
                c.draw_rounded_rect(geo, radius, red.with_alpha(0.4), 8.0);
                c.draw_rounded_rect(geo, radius, red, 2.5);
            });
        }
    }
}

fn gradient(colours: [ti_ui::graphics::Color; 2], opacity: f64) -> [GradientStop; 2] {
    let a = opacity as f32;
    [
        GradientStop::new(0.0, colours[0].with_alpha(a)),
        GradientStop::new(1.0, colours[1].with_alpha(a)),
    ]
}

/// How far the shape sticks out left, up, right and down so that the window cuts that side flat.
fn sticking_out(edge: IslandEdge, r: f64) -> [f64; 4] {
    let side = |e| if edge == e { r } else { 0.0 };
    [
        side(IslandEdge::Left),
        side(IslandEdge::Top),
        side(IslandEdge::Right),
        side(IslandEdge::Bottom),
    ]
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x as f32, y as f32, (x + w) as f32, (y + h) as f32)
}

fn lerp(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

fn fade(from: f64, to: f64, p: f64) -> f64 {
    if from > 0.0 && to > 0.0 {
        lerp(from, to, p)
    } else if to > 0.0 {
        to * ((p - 0.35) / 0.65).clamp(0.0, 1.0)
    } else {
        from * (1.0 - (p / 0.3).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests;
