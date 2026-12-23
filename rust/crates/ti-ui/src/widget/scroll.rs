//! Scrolling: `ScrollView` with the thin overlay bar (`ThinScrollBar`, `OverlayScrollViewer`) and `ScrollRow`, the
//! sideways strip of list chips. The offset stays a fraction, so the small wheel steps of a touchpad add up.

use std::any::Any;

use crate::access::AccessNode;
use crate::graphics::{Color, Rect, Transform2D};
use crate::window::{CursorKind, MouseButton};

use super::{
    Constraints, Event, EventCtx, EventResponse, FocusStop, PaintCtx, Size, Widget, WidgetId,
    offset_pointer_event,
};

/// Width of the bar's place; the thumb is 4 wide at its right edge, 8 while the pointer is on it.
const BAR: f32 = 8.0;
/// The room kept for the bar right of the content (`Margin="0,0,-10,0"`).
pub const SCROLL_GUTTER: f32 = 10.0;
/// Half a system scroll button, the smallest thumb WPF's `Track` makes.
const MIN_THUMB: f32 = 8.5;
/// One wheel notch: three lines.
const NOTCH: f32 = 48.0;

/// Vertical scrolling. Its width includes the gutter, so the content is [`SCROLL_GUTTER`] narrower whether or not the
/// bar shows.
pub struct ScrollView {
    id: WidgetId,
    child: Box<dyn Widget>,
    bounds: Rect,
    max_height: Option<f32>,
    content_height: f32,
    scroll_y: f32,
    thumb_hovered: bool,
    /// The pointer's and the offset's place when the thumb was taken.
    drag: Option<(f32, f32)>,
}

impl ScrollView {
    pub fn new(child: Box<dyn Widget>) -> Self {
        Self {
            id: WidgetId::next(),
            child,
            bounds: Rect::default(),
            max_height: None,
            content_height: 0.0,
            scroll_y: 0.0,
            thumb_hovered: false,
            drag: None,
        }
    }

    pub fn with_max_height(mut self, max_height: f32) -> Self {
        self.max_height = Some(max_height.max(0.0));
        self
    }

    pub fn child_mut(&mut self) -> &mut dyn Widget {
        self.child.as_mut()
    }

    pub fn scroll_y(&self) -> f32 {
        self.scroll_y
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.bounds.height()).max(0.0)
    }

    pub fn set_scroll_y(&mut self, y: f32) {
        self.scroll_y = y.clamp(0.0, self.max_scroll());
    }

    fn viewport(&self) -> Rect {
        let b = self.bounds;
        Rect::new(
            b.left,
            b.top,
            (b.right - SCROLL_GUTTER).max(b.left),
            b.bottom,
        )
    }

    fn track(&self) -> Option<Rect> {
        let b = self.bounds;
        (self.max_scroll() > 0.5).then(|| Rect::new(b.right - BAR, b.top, b.right, b.bottom))
    }

    /// The whole 8 px wide area the thumb answers in.
    pub fn thumb(&self) -> Option<Rect> {
        let track = self.track()?;
        let view = self.bounds.height().max(1.0);
        let height = (track.height() * view / self.content_height.max(view))
            .max(MIN_THUMB)
            .min(track.height());
        let top = track.top + (track.height() - height) * (self.scroll_y / self.max_scroll());
        Some(Rect::new(track.left, top, track.right, top + height))
    }

    fn child_width(width: f32) -> f32 {
        (width - SCROLL_GUTTER).max(0.0)
    }

    /// True when the offset moved.
    fn move_to(&mut self, y: f32) -> bool {
        let before = self.scroll_y;
        self.set_scroll_y(y);
        (self.scroll_y - before).abs() > 0.001
    }

    fn down(&mut self, event: &Event, x: f32, y: f32, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Some(track) = self.track()
            && track.contains(x, y)
            && let Some(thumb) = self.thumb()
        {
            if thumb.contains(x, y) {
                self.drag = Some((y, self.scroll_y));
                return EventResponse::REPAINT.with_capture(self.id);
            }
            // A click beside the thumb moves one page.
            let page = self.bounds.height();
            let to = if y < thumb.top {
                self.scroll_y - page
            } else {
                self.scroll_y + page
            };
            self.move_to(to);
            return EventResponse::REPAINT;
        }
        let event = offset_pointer_event(event, 0.0, self.scroll_y);
        self.child.on_event(&event, ctx)
    }
}

impl Widget for ScrollView {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let size = self.child.measure(Constraints {
            min_width: 0.0,
            min_height: 0.0,
            max_width: if constraints.max_width.is_finite() {
                Self::child_width(constraints.max_width)
            } else {
                f32::INFINITY
            },
            max_height: f32::INFINITY,
        });
        self.content_height = size.height;
        let height = self.max_height.map_or(size.height, |m| size.height.min(m));
        constraints.constrain(Size::new(size.width + SCROLL_GUTTER, height))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let width = Self::child_width(bounds.width());
        let size = self.child.measure(Constraints {
            min_width: width,
            min_height: 0.0,
            max_width: width,
            max_height: f32::INFINITY,
        });
        self.content_height = size.height;
        // Content that shrank takes the offset with it.
        self.scroll_y = self.scroll_y.clamp(0.0, self.max_scroll());
        self.child.arrange(Rect::from_xywh(
            bounds.left,
            bounds.top,
            width,
            size.height.max(bounds.height()),
        ));
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let PaintCtx {
            canvas,
            theme,
            focused,
            hovered,
            window_focused,
            keyboard,
        } = ctx;
        canvas.with_clip_rect(self.viewport(), |canvas| {
            canvas.with_transform(Transform2D::translate(0.0, -self.scroll_y), |canvas| {
                self.child.paint(&mut PaintCtx {
                    canvas,
                    theme,
                    focused: *focused,
                    hovered: *hovered,
                    window_focused: *window_focused,
                    keyboard: *keyboard,
                });
            });
        });
        if let Some(thumb) = self.thumb() {
            let width = if self.thumb_hovered || self.drag.is_some() {
                BAR
            } else {
                4.0
            };
            let t = ctx.theme.text_tertiary;
            let at = Rect::new(thumb.right - width, thumb.top, thumb.right, thumb.bottom);
            ctx.canvas
                .fill_rounded_rect(at, width / 2.0, Color::new(t.r, t.g, t.b, 0.6));
        }
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let first = out.len();
        self.child.access(out);
        for node in &mut out[first..] {
            node.bounds.top -= self.scroll_y;
            node.bounds.bottom -= self.scroll_y;
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        if !self.bounds.contains(x, y) {
            return None;
        }
        if self.track().is_some_and(|t| t.contains(x, y)) || !self.viewport().contains(x, y) {
            return Some(self.id);
        }
        self.child.hit_test(x, y + self.scroll_y).or(Some(self.id))
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        if self.viewport().contains(x, y) {
            self.child.cursor(x, y + self.scroll_y)
        } else {
            CursorKind::Arrow
        }
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.viewport()
            .contains(x, y)
            .then(|| self.child.tooltip(x, y + self.scroll_y))
            .flatten()
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        self.child.collect_focusable(out);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        match *event {
            Event::MouseWheel { delta, x, y } => {
                // What is under the pointer (the notes box) takes the wheel first.
                let inner = Event::MouseWheel {
                    delta,
                    x,
                    y: y + self.scroll_y,
                };
                let response = self.child.on_event(&inner, ctx);
                if response.handled {
                    response
                } else if self.move_to(self.scroll_y - delta as f32 / 120.0 * NOTCH) {
                    EventResponse::REPAINT
                } else {
                    EventResponse::IGNORED
                }
            }
            Event::MouseDown {
                button: MouseButton::Left,
                x,
                y,
                ..
            } => self.down(event, x, y, ctx),
            Event::MouseMove { x, y } => {
                if let Some((from, offset)) = self.drag {
                    if let (Some(track), Some(thumb)) = (self.track(), self.thumb()) {
                        let travel = (track.height() - thumb.height()).max(1.0);
                        if self.move_to(offset + (y - from) / travel * self.max_scroll()) {
                            return EventResponse::REPAINT;
                        }
                    }
                    return EventResponse::HANDLED;
                }
                let over = self.thumb().is_some_and(|t| t.contains(x, y));
                let changed = over != std::mem::replace(&mut self.thumb_hovered, over);
                let mut response = if changed {
                    EventResponse::IGNORED.with_repaint()
                } else {
                    EventResponse::IGNORED
                };
                if !over {
                    let inner = offset_pointer_event(event, 0.0, self.scroll_y);
                    response = response.merge(self.child.on_event(&inner, ctx));
                }
                response
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => {
                self.drag = None;
                EventResponse::REPAINT.with_release_capture()
            }
            Event::MouseLeave => {
                if std::mem::take(&mut self.thumb_hovered) {
                    EventResponse::IGNORED.with_repaint()
                } else {
                    EventResponse::IGNORED
                }
            }
            _ => {
                let inner = offset_pointer_event(event, 0.0, self.scroll_y);
                self.child.on_event(&inner, ctx)
            }
        }
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        if self.id == target {
            return Some(self.on_event(event, ctx));
        }
        let inner = offset_pointer_event(event, 0.0, self.scroll_y);
        self.child.dispatch_to(target, &inner, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A sideways strip without a bar (`ChipScroller`): the wheel moves it a third of its step.
pub struct ScrollRow {
    id: WidgetId,
    child: Box<dyn Widget>,
    bounds: Rect,
    content_width: f32,
    scroll_x: f32,
}

impl ScrollRow {
    pub fn new(child: Box<dyn Widget>) -> Self {
        Self {
            id: WidgetId::next(),
            child,
            bounds: Rect::default(),
            content_width: 0.0,
            scroll_x: 0.0,
        }
    }

    pub fn child_mut(&mut self) -> &mut dyn Widget {
        self.child.as_mut()
    }

    pub fn scroll_x(&self) -> f32 {
        self.scroll_x
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_width - self.bounds.width()).max(0.0)
    }

    pub fn set_scroll_x(&mut self, x: f32) {
        self.scroll_x = x.clamp(0.0, self.max_scroll());
    }
}

impl Widget for ScrollRow {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let size = self.child.measure(Constraints::UNBOUNDED);
        self.content_width = size.width;
        constraints.constrain(size)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.content_width = self.child.measure(Constraints::UNBOUNDED).width;
        self.scroll_x = self.scroll_x.clamp(0.0, self.max_scroll());
        self.child.arrange(Rect::from_xywh(
            bounds.left,
            bounds.top,
            self.content_width.max(bounds.width()),
            bounds.height(),
        ));
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let PaintCtx {
            canvas,
            theme,
            focused,
            hovered,
            window_focused,
            keyboard,
        } = ctx;
        // The focus ring sticks out of a chip by 2 px.
        let b = self.bounds;
        let clip = Rect::new(b.left, b.top - 2.0, b.right, b.bottom + 2.0);
        canvas.with_clip_rect(clip, |canvas| {
            canvas.with_transform(Transform2D::translate(-self.scroll_x, 0.0), |canvas| {
                self.child.paint(&mut PaintCtx {
                    canvas,
                    theme,
                    focused: *focused,
                    hovered: *hovered,
                    window_focused: *window_focused,
                    keyboard: *keyboard,
                });
            });
        });
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let first = out.len();
        self.child.access(out);
        for node in &mut out[first..] {
            node.bounds.left -= self.scroll_x;
            node.bounds.right -= self.scroll_x;
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.bounds
            .contains(x, y)
            .then(|| self.child.hit_test(x + self.scroll_x, y))
            .flatten()
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        self.child.cursor(x + self.scroll_x, y)
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.bounds
            .contains(x, y)
            .then(|| self.child.tooltip(x + self.scroll_x, y))
            .flatten()
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        self.child.collect_focusable(out);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Event::MouseWheel { delta, x, y } = *event {
            if !self.bounds.contains(x, y) || self.max_scroll() <= 0.0 {
                return EventResponse::IGNORED;
            }
            self.set_scroll_x(self.scroll_x - delta as f32 / 3.0);
            return EventResponse::REPAINT;
        }
        let inner = offset_pointer_event(event, self.scroll_x, 0.0);
        self.child.on_event(&inner, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        if self.id == target {
            return Some(self.on_event(event, ctx));
        }
        let inner = offset_pointer_event(event, self.scroll_x, 0.0);
        self.child.dispatch_to(target, &inner, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests;
