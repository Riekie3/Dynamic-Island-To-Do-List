//! The panel's frame: header, list switcher and the places under them, with the margins of `PanelView.xaml`.

use ti_ui::controls::{Button, ButtonStyle};
use ti_ui::graphics::Rect;
use ti_ui::text::{TextStyle, installed_font, measure_text};
use ti_ui::theme::{DISPLAY_FONTS, ICON_FONTS};
use ti_ui::widget::{
    Composite, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Spacer, Widget,
    WidgetId,
};

use super::acts::{Act, Actions, Part};
use super::bottom::{Bottom, SearchBar};
use super::cards::Cards;
use super::quick::{self, Quick};
use super::rows::ListArea;

pub const WIDTH: f32 = 420.0;
const TITLE: &str = "My To-Do List";
pub const MAX_HEIGHT: f32 = 550.0;
/// `Margin="16,12,16,10"`.
const LEFT: f32 = 16.0;
const TOP: f32 = 12.0;
const BOTTOM: f32 = 10.0;
const INNER: f32 = WIDTH - LEFT * 2.0;
const HEADER: f32 = 44.0;
/// The header face's slot.
pub const FACE: (f32, f32) = (105.0, 28.0);

pub struct Root {
    id: WidgetId,
    bounds: Rect,
    /// The title, for a screen reader; it is drawn by the header.
    title: super::widgets::Said,
    search: Button,
    more: Button,
    collapse: Button,
    pub switcher: Box<dyn Widget>,
    /// Searching hides the switcher.
    pub searching: bool,
    pub quick: Quick,
    pub list: ListArea,
    pub bottom: Bottom,
    pub find: SearchBar,
    pub cards: Cards,
    pub outstanding: i32,
    pub mascot: bool,
}

fn icon(actions: &mut Actions, act: Act, glyph: char, name: &str, tip: &str) -> Button {
    Button::new(ButtonStyle::Icon, actions.add(Part::Header, act))
        .icon(glyph)
        .name(name)
        .tooltip_text(tip)
}

fn nothing() -> Box<dyn Widget> {
    Box::new(Spacer::new(0.0, 0.0))
}

fn title_style(color: ti_ui::graphics::Color) -> TextStyle {
    TextStyle::display(20.0, color)
        .with_family(installed_font(&DISPLAY_FONTS))
        .with_semi_bold(true)
        .with_vertical_center(true)
        .with_ellipsis(false)
}

impl Root {
    pub fn new(actions: &mut Actions, menu: Act, list: ListArea) -> Self {
        let text = quick::text_box(actions);
        let quick = Quick::new(text, actions);
        let search = Act::send(&ti_bridge::Command::StartSearch);
        let mut title = super::widgets::Said::new();
        title.set(TITLE);
        Self {
            id: WidgetId::next(),
            title,
            bounds: Rect::default(),
            search: icon(actions, search, '\u{E721}', "Search", "Search (Ctrl+F)"),
            more: icon(actions, menu, '\u{E712}', "More options", "More"),
            collapse: icon(
                actions,
                Act::Collapse,
                '\u{E711}',
                "Collapse",
                "Collapse (Esc)",
            ),
            switcher: nothing(),
            searching: false,
            quick,
            list,
            bottom: Bottom::new(actions),
            find: SearchBar::new(actions),
            cards: Cards::new(actions),
            outstanding: 0,
            mascot: true,
        }
    }

    /// Where the face, or the tick circle without the mascot, goes.
    pub fn face_slot(&self) -> Rect {
        let width = if self.mascot { FACE.0 } else { FACE.1 };
        let top = self.bounds.top + TOP + (HEADER - FACE.1) / 2.0;
        Rect::from_xywh(self.bounds.left + LEFT, top, width, FACE.1)
    }

    fn paint_header(&self, ctx: &mut PaintCtx<'_, '_>) {
        let theme = ctx.theme;
        let slot = self.face_slot();
        if !self.mascot {
            ctx.canvas.fill_rounded_rect(slot, 14.0, theme.accent_soft);
            let tick = TextStyle::body(13.0, theme.accent)
                .with_family(installed_font(&ICON_FONTS))
                .with_align(ti_ui::text::TextAlign::Center)
                .with_vertical_center(true)
                .with_ellipsis(false);
            ctx.canvas.draw_text("\u{E73E}", slot, &tick);
        }
        let style = title_style(theme.text_primary);
        let title = TITLE;
        let width = measure_text(title, 400.0, HEADER, &style).width.ceil();
        let x = slot.right + 12.0;
        let top = self.bounds.top + TOP;
        let at = Rect::from_xywh(x, top - 1.0, width + 2.0, HEADER);
        ctx.canvas.draw_text(title, at, &style);
        let count = self.outstanding.to_string();
        let number = TextStyle::body(12.0, theme.accent)
            .with_semi_bold(true)
            .with_align(ti_ui::text::TextAlign::Center)
            .with_vertical_center(true)
            .with_ellipsis(false);
        let badge = (measure_text(&count, 100.0, 22.0, &number).width.ceil() + 14.0).max(22.0);
        let badge = Rect::from_xywh(x + width + 10.0, top + 11.0, badge, 22.0);
        ctx.canvas.fill_rounded_rect(badge, 11.0, theme.accent_soft);
        ctx.canvas.draw_text(&count, badge, &number);
    }
}

impl Composite for Root {
    /// While a card is open it is all there is to press or focus.
    fn parts(&self) -> Vec<&dyn Widget> {
        if self.cards.open() {
            vec![&self.cards]
        } else {
            self.under()
        }
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        if self.cards.open() {
            vec![&mut self.cards]
        } else {
            self.under_mut()
        }
    }
}

impl Root {
    /// The panel itself.
    fn under(&self) -> Vec<&dyn Widget> {
        let mut parts: Vec<&dyn Widget> =
            vec![&self.title, &self.search, &self.more, &self.collapse];
        if self.searching {
            parts.push(&self.find);
        } else {
            parts.push(self.switcher.as_ref());
            parts.push(&self.quick);
        }
        parts.extend([&self.list as &dyn Widget, &self.bottom]);
        parts
    }

    fn under_mut(&mut self) -> Vec<&mut dyn Widget> {
        let mut parts: Vec<&mut dyn Widget> = vec![
            &mut self.title,
            &mut self.search,
            &mut self.more,
            &mut self.collapse,
        ];
        if self.searching {
            parts.push(&mut self.find);
        } else {
            parts.push(self.switcher.as_mut());
            parts.push(&mut self.quick);
        }
        parts.push(&mut self.list);
        parts.push(&mut self.bottom);
        parts
    }
}

impl Widget for Root {
    ti_ui::composite_widget!();

    /// As high as its content, the list taking what is left of 550 (or of less, on a small screen).
    fn measure(&mut self, constraints: Constraints) -> Size {
        let limit = constraints.max_height.min(MAX_HEIGHT);
        let tight = Constraints {
            min_width: INNER,
            max_width: INNER,
            ..Constraints::UNBOUNDED
        };
        let mut used = TOP + HEADER + BOTTOM;
        if self.searching {
            used += 10.0 + SearchBar::HEIGHT + 8.0;
        } else {
            used += 6.0 + self.switcher.measure(tight).height;
            used += self.quick.measure(tight).height;
        }
        used += self.bottom.measure(tight).height;
        let list = self.list.measure(Constraints {
            max_height: (limit - used).max(0.0),
            ..tight
        });
        let card = self.cards.measure(tight).height;
        Size::new(WIDTH, (used + list.height).max(card).min(limit))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.title.arrange(Rect::from_xywh(
            bounds.left + LEFT,
            bounds.top + TOP,
            WIDTH / 2.0,
            HEADER,
        ));
        self.bounds = bounds;
        let tight = Constraints {
            min_width: INNER,
            max_width: INNER,
            ..Constraints::UNBOUNDED
        };
        let (left, right) = (bounds.left + LEFT, bounds.left + LEFT + INNER);
        let top = bounds.top + TOP;
        for (button, from_right) in [
            (&mut self.collapse, 32.0),
            (&mut self.more, 64.0),
            (&mut self.search, 96.0),
        ] {
            button.arrange(Rect::from_xywh(right - from_right, top + 6.0, 32.0, 32.0));
        }
        let mut y = top + HEADER;
        if self.searching {
            self.find
                .arrange(Rect::from_xywh(left, y + 10.0, INNER, SearchBar::HEIGHT));
            y += 10.0 + SearchBar::HEIGHT + 8.0;
        } else {
            let height = self.switcher.measure(tight).height;
            self.switcher
                .arrange(Rect::from_xywh(left, y + 6.0, INNER, height));
            y += 6.0 + height;
            let height = self.quick.measure(tight).height;
            self.quick.arrange(Rect::from_xywh(left, y, INNER, height));
            y += height;
        }
        let footer = self.bottom.measure(tight).height;
        let bottom = bounds.bottom - BOTTOM;
        self.bottom
            .arrange(Rect::from_xywh(left, bottom - footer, INNER, footer));
        let list = (bottom - footer - y).max(0.0);
        self.list.arrange(Rect::from_xywh(left, y, INNER, list));
        self.cards.arrange(bounds);
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        self.paint_header(ctx);
        // The panel behind a card is disabled (`HasOverlay` in the XAML).
        ctx.disabled = self.cards.open();
        for part in self.under() {
            part.paint(ctx);
        }
        ctx.disabled = false;
        self.cards.paint(ctx);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        self.event_parts(event, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.dispatch_parts(target, event, ctx)
    }
}
