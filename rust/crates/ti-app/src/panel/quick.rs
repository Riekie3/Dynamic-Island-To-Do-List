//! "3. Quick add": the box with its list tag, priority and round button, and the line under it that says which date
//! the typed words meant.

use std::any::Any;
use std::time::Instant;

use ti_bridge::{Command, QuickAdd};
use ti_ui::anim::{Animator, Ease};
use ti_ui::controls::{BoxStyle, Button, ButtonStyle, PriorityChip, TextBox};
use ti_ui::graphics::{Color, Rect, Transform2D};
use ti_ui::text::{TextStyle, installed_font, measure_text};
use ti_ui::theme::ICON_FONTS;
use ti_ui::widget::{
    Composite, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};
use ti_ui::window::MouseButton;

use super::acts::{Act, Actions, Part, entry};
use super::switcher::colour;

const VK_RETURN: u16 = 0x0D;
const SHAKE: u32 = 1;
/// `Margin="0,10,0,8"` and `Height="50"`.
const ABOVE: f32 = 10.0;
const HEIGHT: f32 = 50.0;
const BELOW: f32 = 8.0;
/// The typed-date line: `Margin="6,-2,0,6"`, `Height="24"`.
const DATE_LINE: f32 = 28.0;

/// The list new tasks go to, as a small tag.
struct ListTag {
    id: WidgetId,
    name: String,
    dot: Color,
    bounds: Rect,
}

fn tag_text(color: Color) -> TextStyle {
    TextStyle::body(12.0, color).with_vertical_center(true)
}

impl Widget for ListTag {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let style = tag_text(Color::WHITE).with_ellipsis(false);
        let text = measure_text(&self.name, 400.0, 24.0, &style)
            .width
            .ceil()
            .min(86.0);
        constraints.constrain(Size::new(9.0 + 6.0 + 6.0 + text + 9.0, 24.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let b = self.bounds;
        ctx.canvas
            .fill_rounded_rect(b, 12.0, ctx.theme.surface_pressed);
        let middle = (b.top + b.bottom) / 2.0;
        ctx.canvas
            .fill_ellipse(b.left + 12.0, middle, 3.0, 3.0, self.dot);
        let text = Rect::new(b.left + 21.0, b.top, b.right - 8.0, b.bottom);
        ctx.canvas
            .draw_text(&self.name, text, &tag_text(ctx.theme.text_secondary));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct Quick {
    id: WidgetId,
    bounds: Rect,
    pub text: TextBox,
    list: Option<Button>,
    priority: Button,
    add: Button,
    clear_date: Button,
    typed_date: Option<String>,
    said: super::widgets::Said,
    /// The menus of a right click.
    priorities: ti_ui::widget::ActionId,
    list_id: WidgetId,
    priority_id: WidgetId,
    shake: Animator,
}

/// The box keeps its caret and history, so it is made once; its actions are never forgotten.
pub fn text_box(actions: &mut Actions) -> TextBox {
    TextBox::new(BoxStyle::QuickAdd, "Add a new task", "")
        .hint("Add a new task…")
        .max_units(500)
        .on_change(actions.add(Part::Header, Act::QuickTyped))
        .on_preview_key(VK_RETURN, false, actions.add(Part::Header, Act::QuickAdd))
        .on_menu(actions.add(Part::Header, Act::EditMenu))
}

fn priority_menu() -> Act {
    let set = |priority| Act::send(&Command::SetPriority { priority });
    Act::Menu(vec![
        entry("High", set("High")),
        entry("Medium", set("Medium")),
        entry("Low", set("Low")),
    ])
}

/// What the buttons depend on.
pub struct Look<'a> {
    pub quick: &'a QuickAdd,
    pub typed_date: Option<&'a str>,
    /// The lists a new task can go to: id and name.
    pub lists: Vec<(i64, String)>,
}

impl Quick {
    pub fn new(text: TextBox, actions: &mut Actions) -> Self {
        let none = ti_ui::widget::ActionId(0);
        let add = actions.add(Part::Header, Act::QuickAdd);
        let clear = actions.add(Part::Header, Act::send(&Command::IgnoreTypedDate));
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
            text,
            list: None,
            priority: Button::new(ButtonStyle::Bare, none),
            add: Button::new(ButtonStyle::PrimaryRound, add)
                .icon('\u{E72A}')
                .name("Add task")
                .tooltip_text("Add (Enter)"),
            clear_date: Button::new(ButtonStyle::SmallIcon, clear)
                .size(Some(22.0), Some(22.0))
                .icon('\u{E711}')
                .name("Ignore the date")
                .tooltip_text("Ignore the date"),
            typed_date: None,
            said: super::widgets::Said::new(),
            priorities: none,
            list_id: WidgetId::next(),
            priority_id: WidgetId::next(),
            shake: Animator::new(),
        }
    }

    pub fn update(&mut self, look: &Look<'_>, actions: &mut Actions) {
        actions.forget(Part::Quick);
        let quick = look.quick;
        // Only what differs, or the caret would jump.
        if self.text.text() != quick.text {
            self.text.set_text(quick.text.clone());
        }
        let lists = look
            .lists
            .iter()
            .map(|(id, name)| {
                Some(super::acts::Entry {
                    label: name.clone().into(),
                    act: Act::send(&Command::QuickAddList { id: *id }),
                    enabled: true,
                    name: None,
                })
            })
            .collect();
        self.list = quick.show_list.then(|| {
            let tag = ListTag {
                id: WidgetId::next(),
                name: quick.list_name.clone(),
                dot: colour(&quick.list_color),
                bounds: Rect::default(),
            };
            Button::new(
                ButtonStyle::Bare,
                actions.add(Part::Quick, Act::Menu(lists)),
            )
            .with_id(self.list_id)
            .child(Box::new(tag))
            .name("List for new tasks")
            .tooltip_text("List for new tasks")
        });
        let cycle = actions.add(Part::Quick, Act::send(&Command::CyclePriority));
        self.priority = Button::new(ButtonStyle::Bare, cycle)
            .with_id(self.priority_id)
            .child(Box::new(PriorityChip::new(quick.priority.clone())))
            .name("Priority")
            .tooltip_text("Priority (click to change, right-click to pick)");
        self.priorities = actions.add(Part::Quick, priority_menu());
        self.typed_date = look.typed_date.map(str::to_owned);
        self.said.set(look.typed_date.unwrap_or_default());
    }

    /// The box refused an empty task.
    pub fn shake(&mut self, now: Instant) {
        let frames = [
            (0.0, 0.0),
            (40.0, -4.0),
            (80.0, 4.0),
            (120.0, -3.0),
            (160.0, 3.0),
            (200.0, 0.0),
        ];
        self.shake.keys(SHAKE, &frames, Ease::Linear, now);
    }

    pub fn needs_frames(&self) -> bool {
        self.shake.is_active()
    }

    pub fn tick(&mut self, now: Instant) {
        self.shake.tick(now);
    }

    fn date_text_width(&self) -> f32 {
        let style = tag_text(Color::WHITE)
            .with_semi_bold(true)
            .with_ellipsis(false);
        self.typed_date
            .as_deref()
            .map_or(0.0, |t| measure_text(t, 400.0, 24.0, &style).width.ceil())
    }
}

impl Composite for Quick {
    fn parts(&self) -> Vec<&dyn Widget> {
        let mut parts: Vec<&dyn Widget> = vec![&self.text];
        if let Some(list) = &self.list {
            parts.push(list);
        }
        parts.extend([&self.priority as &dyn Widget, &self.add]);
        parts.push(&self.said);
        if self.typed_date.is_some() {
            parts.push(&self.clear_date);
        }
        parts
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        let mut parts: Vec<&mut dyn Widget> = vec![&mut self.text];
        if let Some(list) = &mut self.list {
            parts.push(list);
        }
        parts.push(&mut self.priority);
        parts.push(&mut self.add);
        parts.push(&mut self.said);
        if self.typed_date.is_some() {
            parts.push(&mut self.clear_date);
        }
        parts
    }
}

impl Widget for Quick {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        let date = if self.typed_date.is_some() {
            DATE_LINE
        } else {
            0.0
        };
        constraints.constrain(Size::new(
            constraints.max_width,
            ABOVE + HEIGHT + BELOW + date,
        ))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let middle = bounds.top + ABOVE + HEIGHT / 2.0;
        let at = |right: f32, size: Size| {
            Rect::from_xywh(
                right - size.width,
                middle - size.height / 2.0,
                size.width,
                size.height,
            )
        };
        let loose = Constraints::UNBOUNDED;
        let mut right = bounds.right - 7.0;
        self.add.arrange(at(right, Size::new(36.0, 36.0)));
        right -= 36.0;
        let size = self.priority.measure(loose);
        right -= 8.0;
        self.priority.arrange(at(right, size));
        right -= size.width;
        if let Some(list) = &mut self.list {
            let size = list.measure(loose);
            right -= 8.0;
            list.arrange(at(right, size));
            right -= size.width;
        }
        // The plus sign is 13 wide at 14 from the edge; the box starts 10 after it.
        let left = bounds.left + 14.0 + 13.0 + 10.0;
        self.text
            .arrange(Rect::new(left, middle - 15.0, right - 8.0, middle + 15.0));
        if self.typed_date.is_some() {
            let x = bounds.left + 6.0 + 12.0 + 6.0 + self.date_text_width() + 6.0;
            let y = bounds.top + ABOVE + HEIGHT + BELOW - 2.0 + 1.0;
            self.clear_date.arrange(Rect::from_xywh(x, y, 22.0, 22.0));
            self.said
                .arrange(Rect::new(bounds.left + 24.0, y, x - 6.0, y + 22.0));
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let b = self.bounds;
        let theme = ctx.theme;
        let card = Rect::from_xywh(b.left, b.top + ABOVE, b.width(), HEIGHT);
        let shift = self.shake.value(SHAKE) as f32;
        let icons = installed_font(&ICON_FONTS);
        let icon = |size: f32, color| {
            TextStyle::body(size, color)
                .with_family(icons)
                .with_vertical_center(true)
                .with_ellipsis(false)
        };
        let PaintCtx {
            canvas,
            theme: _,
            focused,
            hovered,
            window_focused,
            keyboard,
            disabled,
        } = ctx;
        canvas.with_transform(Transform2D::translate(shift, 0.0), |canvas| {
            canvas.fill_rounded_rect(card, 14.0, theme.surface_raised);
            let plus = Rect::from_xywh(card.left + 14.0, card.top, 16.0, HEIGHT);
            canvas.draw_text("\u{E710}", plus, &icon(13.0, theme.text_tertiary));
            let mut inner = PaintCtx {
                canvas,
                theme,
                focused: *focused,
                hovered: *hovered,
                window_focused: *window_focused,
                keyboard: *keyboard,
                disabled: *disabled,
            };
            self.text.paint(&mut inner);
            if let Some(list) = &self.list {
                list.paint(&mut inner);
            }
            self.priority.paint(&mut inner);
            self.add.paint(&mut inner);
        });
        if let Some(date) = &self.typed_date {
            let y = card.bottom + BELOW - 2.0;
            let glyph = Rect::from_xywh(b.left + 6.0, y + 1.0, 14.0, 24.0);
            ctx.canvas
                .draw_text("\u{E823}", glyph, &icon(12.0, theme.accent));
            let at = Rect::from_xywh(b.left + 24.0, y, self.date_text_width() + 2.0, 24.0);
            let style = tag_text(theme.accent)
                .with_semi_bold(true)
                .with_ellipsis(false);
            ctx.canvas.draw_text(date, at, &style);
            self.clear_date.paint(ctx);
        }
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Event::MouseUp {
            button: MouseButton::Right,
            x,
            y,
            ..
        } = *event
            && self.priority.bounds().contains(x, y)
        {
            let mut response = EventResponse::HANDLED;
            response.clicked = Some(self.priorities);
            return response;
        }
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
