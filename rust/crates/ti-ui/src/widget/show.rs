//! A widget that can be hidden (`Visibility="Collapsed"`): no size, no paint, no focus, no clicks.

use std::any::Any;

use crate::access::AccessNode;
use crate::graphics::Rect;
use crate::window::CursorKind;

use super::{
    Constraints, Event, EventCtx, EventResponse, FocusStop, PaintCtx, Size, Widget, WidgetId,
};

pub struct Show {
    id: WidgetId,
    child: Box<dyn Widget>,
    visible: bool,
    bounds: Rect,
}

impl Show {
    pub fn new(child: Box<dyn Widget>, visible: bool) -> Self {
        Self {
            id: WidgetId::next(),
            child,
            visible,
            bounds: Rect::default(),
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn child_mut(&mut self) -> &mut dyn Widget {
        self.child.as_mut()
    }
}

impl Widget for Show {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        if self.visible {
            self.child.measure(constraints)
        } else {
            Size::new(0.0, 0.0)
        }
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        if self.visible {
            self.child.arrange(bounds);
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        if self.visible {
            self.child.paint(ctx);
        }
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        if self.visible {
            self.child.access(out);
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.visible.then(|| self.child.hit_test(x, y)).flatten()
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        if self.visible {
            self.child.cursor(x, y)
        } else {
            CursorKind::Arrow
        }
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.visible.then(|| self.child.tooltip(x, y)).flatten()
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        if self.visible {
            self.child.collect_focusable(out);
        }
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if self.visible {
            self.child.on_event(event, ctx)
        } else {
            EventResponse::IGNORED
        }
    }

    // A hidden widget still hears a targeted event (it loses the focus it had).
    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.child.dispatch_to(target, event, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
