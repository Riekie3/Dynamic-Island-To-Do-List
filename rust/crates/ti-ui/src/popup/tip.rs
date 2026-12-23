//! The words of a `ToolTip`.

use std::any::Any;

use crate::graphics::{Color, Rect};
use crate::text::{TextStyle, measure_text};
use crate::widget::{Constraints, PaintCtx, Size, Widget, WidgetId};

/// Longer tips wrap.
const WIDEST: f32 = 360.0;

pub struct TipText {
    id: WidgetId,
    text: String,
    bounds: Rect,
}

impl TipText {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: WidgetId::next(),
            text: text.into(),
            bounds: Rect::default(),
        }
    }

    fn style(color: Color) -> TextStyle {
        TextStyle::body(12.0, color).with_wrap(true)
    }
}

impl Widget for TipText {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let size = measure_text(&self.text, WIDEST, 1000.0, &Self::style(Color::WHITE));
        constraints.constrain(Size::new(size.width.ceil() + 1.0, size.height.ceil()))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let style = Self::style(ctx.theme.text_primary);
        ctx.canvas.draw_text(&self.text, self.bounds, &style);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
