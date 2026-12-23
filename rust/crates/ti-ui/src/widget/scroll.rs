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

/// The thin bar along the right edge of `bounds`, shared by [`ScrollView`] and the row list.
#[derive(Default)]
pub(super) struct Bar {
    hovered: bool,
    /// The pointer's and the offset's place when the thumb was taken.
    drag: Option<(f32, f32)>,
}

/// What the bar needs to know: where it is, how long the content is and how far it is scrolled.
#[derive(Clone, Copy)]
pub(super) struct Span {
    pub bounds: Rect,
    pub content: f32,
    pub offset: f32,
}

/// What a pointer event did to the bar.
pub(super) enum BarHit {
    /// Not the bar's business.
    Pass,
    /// The thumb was taken: capture the pointer.
    Take,
    /// Scroll to this offset.
    To(f32),
    Repaint,
    Release,
}

impl Span {
    pub fn max(&self) -> f32 {
        (self.content - self.bounds.height()).max(0.0)
    }

    pub fn track(&self) -> Option<Rect> {
        let b = self.bounds;
        (self.max() > 0.5).then(|| Rect::new(b.right - BAR, b.top, b.right, b.bottom))
    }

    /// The whole 8 px wide area the thumb answers in.
    pub fn thumb(&self) -> Option<Rect> {
        let track = self.track()?;
        let view = self.bounds.height().max(1.0);
        let height = (track.height() * view / self.content.max(view))
            .max(MIN_THUMB)
            .min(track.height());
        let top = track.top + (track.height() - height) * (self.offset / self.max()).min(1.0);
        Some(Rect::new(track.left, top, track.right, top + height))
    }
}

impl Bar {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn event(&mut self, event: &Event, span: Span) -> BarHit {
        match *event {
            Event::MouseDown {
                button: MouseButton::Left,
                x,
                y,
                ..
            } if span.track().is_some_and(|t| t.contains(x, y)) => {
                let Some(thumb) = span.thumb() else {
                    return BarHit::Pass;
                };
                if thumb.contains(x, y) {
                    self.drag = Some((y, span.offset));
                    return BarHit::Take;
                }
                // A click beside the thumb moves one page.
                let page = span.bounds.height();
                BarHit::To(if y < thumb.top {
                    span.offset - page
                } else {
                    span.offset + page
                })
            }
            Event::MouseMove { x, y } => {
                if let Some((from, offset)) = self.drag {
                    let (Some(track), Some(thumb)) = (span.track(), span.thumb()) else {
                        return BarHit::Repaint;
                    };
                    let travel = (track.height() - thumb.height()).max(1.0);
                    return BarHit::To(offset + (y - from) / travel * span.max());
                }
                let over = span.thumb().is_some_and(|t| t.contains(x, y));
                if over != std::mem::replace(&mut self.hovered, over) {
                    BarHit::Repaint
                } else {
                    BarHit::Pass
                }
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => {
                self.drag = None;
                BarHit::Release
            }
            Event::MouseLeave if std::mem::take(&mut self.hovered) => BarHit::Repaint,
            _ => BarHit::Pass,
        }
    }

    /// Whether the pointer is on the thumb, so what is behind gets no hover.
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    pub fn paint(&self, ctx: &mut PaintCtx<'_, '_>, span: Span) {
        let Some(thumb) = span.thumb() else {
            return;
        };
        let width = if self.hovered || self.drag.is_some() {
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

/// Vertical scrolling. Its width includes the gutter, so the content is [`SCROLL_GUTTER`] narrower whether or not the
/// bar shows.
pub struct ScrollView {
    id: WidgetId,
    child: Box<dyn Widget>,
    bounds: Rect,
    max_height: Option<f32>,
    content_height: f32,
    scroll_y: f32,
    bar: Bar,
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
            bar: Bar::default(),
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

    fn span(&self) -> Span {
        Span {
            bounds: self.bounds,
            content: self.content_height,
            offset: self.scroll_y,
        }
    }

    pub fn thumb(&self) -> Option<Rect> {
        self.span().thumb()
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
            disabled,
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
                    disabled: *disabled,
                });
            });
        });
        self.bar.paint(ctx, self.span());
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
        if self.span().track().is_some_and(|t| t.contains(x, y)) || !self.viewport().contains(x, y)
        {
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
        if let Event::MouseWheel { delta, x, y } = *event {
            // What is under the pointer (the notes box) takes the wheel first.
            let inner = Event::MouseWheel {
                delta,
                x,
                y: y + self.scroll_y,
            };
            let response = self.child.on_event(&inner, ctx);
            return if response.handled {
                response
            } else if self.move_to(self.scroll_y - delta as f32 / 120.0 * NOTCH) {
                EventResponse::REPAINT
            } else {
                EventResponse::IGNORED
            };
        }
        let mut repaint = false;
        match self.bar.event(event, self.span()) {
            BarHit::Take => return EventResponse::REPAINT.with_capture(self.id),
            BarHit::Release => return EventResponse::REPAINT.with_release_capture(),
            BarHit::To(y) => {
                self.move_to(y);
                return EventResponse::REPAINT;
            }
            BarHit::Repaint if self.bar.dragging() || self.bar.hovered() => {
                return EventResponse::IGNORED.with_repaint();
            }
            BarHit::Repaint => repaint = true,
            BarHit::Pass => {}
        }
        let inner = offset_pointer_event(event, 0.0, self.scroll_y);
        let mut response = self.child.on_event(&inner, ctx);
        response.needs_repaint |= repaint;
        response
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
            disabled,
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
                    disabled: *disabled,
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
