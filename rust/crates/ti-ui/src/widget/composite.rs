//! For a widget made of named parts: it gives its parts in painting order, and these forward what a [`Widget`]
//! must forward. A hidden part is a [`super::Show`].

use crate::access::AccessNode;
use crate::window::CursorKind;

use super::{Event, EventCtx, EventResponse, FocusStop, PaintCtx, Widget, WidgetId};

pub trait Composite {
    fn parts(&self) -> Vec<&dyn Widget>;
    fn parts_mut(&mut self) -> Vec<&mut dyn Widget>;

    fn paint_parts(&self, ctx: &mut PaintCtx<'_, '_>) {
        for part in self.parts() {
            part.paint(ctx);
        }
    }

    fn access_parts(&self, out: &mut Vec<AccessNode>) {
        for part in self.parts() {
            part.access(out);
        }
    }

    fn hit_parts(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.parts().iter().rev().find_map(|p| p.hit_test(x, y))
    }

    fn cursor_parts(&self, x: f32, y: f32) -> CursorKind {
        self.parts()
            .iter()
            .rev()
            .find(|p| p.bounds().contains(x, y))
            .map_or(CursorKind::Arrow, |p| p.cursor(x, y))
    }

    fn tooltip_parts(&self, x: f32, y: f32) -> Option<&str> {
        self.parts()
            .into_iter()
            .rev()
            .filter(|p| p.bounds().contains(x, y))
            .find_map(|p| p.tooltip(x, y))
    }

    fn focusable_parts(&self, out: &mut Vec<FocusStop>) {
        for part in self.parts() {
            part.collect_focusable(out);
        }
    }

    /// Pointer events go to the part under the pointer, the topmost first.
    fn event_parts(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        let (x, y) = match *event {
            Event::MouseMove { x, y }
            | Event::MouseDown { x, y, .. }
            | Event::MouseDoubleClick { x, y, .. }
            | Event::MouseUp { x, y, .. }
            | Event::MouseWheel { x, y, .. } => (x, y),
            _ => return EventResponse::IGNORED,
        };
        for part in self.parts_mut().into_iter().rev() {
            if part.bounds().contains(x, y) {
                let response = part.on_event(event, ctx);
                if response.handled {
                    return response;
                }
            }
        }
        EventResponse::IGNORED
    }

    fn dispatch_parts(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.parts_mut()
            .into_iter()
            .find_map(|p| p.dispatch_to(target, event, ctx))
    }
}

/// The [`Widget`] methods of a [`Composite`] with a field `id` and a field `bounds`; `measure` and `arrange` are
/// written by hand.
#[macro_export]
macro_rules! composite_widget {
    () => {
        fn id(&self) -> $crate::widget::WidgetId {
            self.id
        }

        fn bounds(&self) -> $crate::graphics::Rect {
            self.bounds
        }

        fn hit_test(&self, x: f32, y: f32) -> Option<$crate::widget::WidgetId> {
            $crate::widget::Composite::hit_parts(self, x, y)
        }

        fn cursor(&self, x: f32, y: f32) -> $crate::window::CursorKind {
            $crate::widget::Composite::cursor_parts(self, x, y)
        }

        fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
            $crate::widget::Composite::tooltip_parts(self, x, y)
        }

        fn access(&self, out: &mut Vec<$crate::access::AccessNode>) {
            $crate::widget::Composite::access_parts(self, out);
        }

        fn collect_focusable(&self, out: &mut Vec<$crate::widget::FocusStop>) {
            $crate::widget::Composite::focusable_parts(self, out);
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    };
}
