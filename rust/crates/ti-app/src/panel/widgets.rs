//! Small widgets only the panel needs.

use std::any::Any;

use ti_ui::access::{AccessNode, Role};
use ti_ui::graphics::{Brush, Canvas, GradientStop, Rect};
use ti_ui::theme::mascot;
use ti_ui::widget::{Constraints, PaintCtx, Size, Widget, WidgetId};

/// Words a screen reader can find that something else draws. It takes no space and no clicks.
pub struct Said {
    id: WidgetId,
    text: String,
    bounds: Rect,
}

impl Said {
    pub fn new() -> Self {
        Self {
            id: WidgetId::next(),
            text: String::new(),
            bounds: Rect::default(),
        }
    }

    pub fn set(&mut self, text: &str) {
        text.clone_into(&mut self.text);
    }
}

impl Widget for Said {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, _constraints: Constraints) -> Size {
        Size::new(0.0, 0.0)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, _ctx: &mut PaintCtx<'_, '_>) {}

    fn access(&self, out: &mut Vec<AccessNode>) {
        if !self.text.is_empty() {
            out.push(AccessNode::new(
                self.id,
                Role::Label,
                self.text.as_str(),
                self.bounds,
            ));
        }
    }

    fn hit_test(&self, _x: f32, _y: f32) -> Option<WidgetId> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A 1 px separator with a margin above and below it and at its sides.
pub struct Line {
    id: WidgetId,
    margin: (f32, f32),
    bounds: Rect,
}

impl Line {
    pub fn new(above: f32, side: f32) -> Self {
        Self {
            id: WidgetId::next(),
            margin: (above, side),
            bounds: Rect::default(),
        }
    }
}

impl Widget for Line {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(0.0, self.margin.0 * 2.0 + 1.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let b = self.bounds;
        let line = Rect::from_xywh(
            b.left + self.margin.1,
            b.top + self.margin.0,
            b.width() - self.margin.1 * 2.0,
            1.0,
        );
        ctx.canvas.fill_rect(line, ctx.theme.stroke);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The small pill behind the header face (`FaceRig.AddShell`), in the rig's own coordinates. A WPF rectangle's
/// stroke lies inside it.
pub fn face_shell(canvas: &mut Canvas<'_>) {
    let pill = Rect::from_xywh(4.0, 4.0, 232.0, 56.0);
    let inside = |by: f32| {
        Rect::new(
            pill.left + by,
            pill.top + by,
            pill.right - by,
            pill.bottom - by,
        )
    };
    let stops = |c: [ti_ui::graphics::Color; 2]| {
        [GradientStop::new(0.0, c[0]), GradientStop::new(1.0, c[1])]
    };
    canvas.draw_rounded_rect(inside(3.5), 24.5, mascot::GLOW_RING.with_alpha(0.22), 7.0);
    let body = stops(mascot::BODY);
    let brush = Brush::LinearGradient {
        start: (pill.left, pill.top),
        end: (pill.left, pill.bottom),
        stops: &body,
    };
    canvas.fill_rounded_rect_brush(pill, 28.0, &brush);
    let gloss = Rect::from_xywh(14.0, 8.0, 212.0, 20.0);
    canvas.fill_rounded_rect(gloss, 10.0, mascot::GLOSS);
    let outline = stops(mascot::OUTLINE);
    let brush = Brush::LinearGradient {
        start: (pill.left, pill.top),
        end: (pill.right, pill.bottom),
        stops: &outline,
    };
    canvas.draw_rounded_rect_brush(inside(1.0), 27.0, &brush, 2.0);
}
