//! "2. List switcher": the row of list chips, or the drop-down button with its menu.

use std::collections::HashMap;

use ti_bridge::{Chip, Command};
use ti_ui::controls::{Button, ButtonStyle, Part as Piece};
use ti_ui::graphics::{Color, Rect, Transform2D};
use ti_ui::widget::{
    ActionId, Composite, Constraints, Edges, Event, EventCtx, EventResponse, PaintCtx, ScrollRow,
    ScrollView, Size, Stack, StackChild, Widget, WidgetId,
};
use ti_ui::window::MouseButton;

use super::acts::{Act, Actions, Entry, Part, named};
use super::drag::Shifts;

/// `#RRGGBB` of a list.
pub fn colour(hex: &str) -> Color {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x808080);
    let [_, r, g, b] = value.to_be_bytes();
    Color::from_rgb8(r, g, b)
}

/// The ids of the chip buttons, kept over rebuilds so the keyboard focus stays where it was.
pub type Ids = HashMap<i64, WidgetId>;

fn id_of(ids: &mut Ids, chip: i64) -> WidgetId {
    *ids.entry(chip).or_insert_with(WidgetId::next)
}

/// Rename, colour, move and delete, as the chip's context menu has them.
fn menu_of(chip: &Chip, drop_down: bool) -> Vec<Option<Entry>> {
    let id = chip.id;
    let moved = |label, name, direction, enabled| {
        let act = Act::send(&Command::MoveList { id, direction });
        Some(Entry {
            label: std::borrow::Cow::Borrowed(label),
            act,
            enabled,
            name: Some(name),
        })
    };
    let (back, on) = if drop_down {
        (("Move up", "Move list up"), ("Move down", "Move list down"))
    } else {
        (
            ("Move left", "Move list left"),
            ("Move right", "Move list right"),
        )
    };
    vec![
        named(
            "Rename…",
            "Rename list",
            Act::send(&Command::RenameList { id }),
        ),
        named(
            "Change colour…",
            "Change list colour",
            Act::send(&Command::RenameList { id }),
        ),
        moved(back.0, back.1, -1, chip.can_move_left),
        moved(on.0, on.1, 1, chip.can_move_right),
        named(
            "Delete list…",
            "Delete list",
            Act::send(&Command::DeleteListCard { id }),
        ),
    ]
}

fn dot(chip: &Chip, size: f32, gap: f32) -> Option<Piece> {
    (!chip.is_all).then(|| Piece::Dot {
        color: colour(&chip.color),
        size,
        gap,
    })
}

fn text(value: impl Into<String>, secondary: bool, gap: f32, fill: bool) -> Piece {
    Piece::Text {
        text: value.into(),
        secondary,
        gap,
        max_width: f32::INFINITY,
        fill,
    }
}

/// A chip that can be drawn beside its place while another is dragged past it.
struct Slid {
    id: WidgetId,
    bounds: Rect,
    list: i64,
    button: Button,
    /// The number of open tasks, for a screen reader.
    said: super::widgets::Said,
    shifts: Shifts,
}

impl Composite for Slid {
    fn parts(&self) -> Vec<&dyn Widget> {
        vec![&self.button, &self.said]
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        vec![&mut self.button, &mut self.said]
    }
}

impl Widget for Slid {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        self.button.measure(constraints)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.button.arrange(bounds);
        self.said.arrange(bounds);
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let Some(&(dx, alpha)) = self.shifts.borrow().get(&self.list) else {
            self.paint_parts(ctx);
            return;
        };
        let at = self.button.bounds();
        let around = Rect::new(
            at.left + dx - 4.0,
            at.top - 4.0,
            at.right + dx + 4.0,
            at.bottom + 4.0,
        );
        let PaintCtx {
            canvas,
            theme,
            focused,
            hovered,
            window_focused,
            keyboard,
            disabled,
        } = ctx;
        canvas.with_opacity_layer(alpha, around, |c| {
            c.with_transform(Transform2D::translate(dx, 0.0), |canvas| {
                self.button.paint(&mut PaintCtx {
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

/// The chips side by side; a right click on one opens its menu.
struct Strip {
    id: WidgetId,
    row: Stack,
    /// The menu of each list that has one, by the place of its chip in the row.
    menus: Vec<(usize, ActionId)>,
    bounds: Rect,
}

impl Composite for Strip {
    fn parts(&self) -> Vec<&dyn Widget> {
        vec![&self.row]
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        vec![&mut self.row]
    }
}

impl Widget for Strip {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        self.row.measure(constraints)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.row.arrange(bounds);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Event::MouseUp {
            button: MouseButton::Right,
            x,
            y,
            ..
        } = *event
        {
            let under = self
                .menus
                .iter()
                .find(|(place, _)| self.row.children()[*place].widget.bounds().contains(x, y));
            if let Some(&(_, menu)) = under {
                let mut response = EventResponse::HANDLED;
                response.clicked = Some(menu);
                return response;
            }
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

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        self.paint_parts(ctx);
    }
}

fn new_list(actions: &mut Actions, ids: &mut Ids, size: f32) -> Box<Button> {
    let action = actions.add(Part::Switcher, Act::send(&Command::CardNewList));
    Box::new(
        Button::new(ButtonStyle::Icon, action)
            .with_id(id_of(ids, i64::MIN))
            .font_size(11.0)
            .icon('\u{E710}')
            .size(Some(size), Some(size))
            .name("New list")
            .tooltip_text("New list"),
    )
}

/// The chip row, scrolled sideways by the wheel when it does not fit.
pub fn chips(
    chips: &[Chip],
    accent: Color,
    actions: &mut Actions,
    ids: &mut Ids,
    shifts: &Shifts,
) -> Box<dyn Widget> {
    actions.forget(Part::Switcher);
    let mut row = Stack::horizontal().with_spacing(6.0);
    let mut menus = Vec::new();
    for (place, chip) in chips.iter().enumerate() {
        let select = actions.add(
            Part::Switcher,
            Act::send(&Command::SelectList { id: chip.id }),
        );
        let parts = dot(chip, 6.0, 6.0)
            .into_iter()
            .chain([
                text(chip.name.as_str(), false, 5.0, false),
                text(chip.count.to_string(), true, 0.0, false),
            ])
            .collect();
        let strong = if chip.is_all {
            accent
        } else {
            colour(&chip.color)
        };
        let button = Button::new(ButtonStyle::ListChip, select)
            .with_id(id_of(ids, chip.id))
            .parts(parts)
            .colors(strong, strong.with_alpha8(0x33))
            .selected(chip.selected)
            .name(chip.name.as_str());
        row.push(Box::new(Slid {
            id: WidgetId::next(),
            bounds: Rect::default(),
            list: chip.id,
            button,
            said: {
                let mut said = super::widgets::Said::new();
                said.set(&chip.count.to_string());
                said
            },
            shifts: shifts.clone(),
        }));
        if !chip.built_in {
            menus.push((
                place,
                actions.add(Part::Switcher, Act::Menu(menu_of(chip, false))),
            ));
        }
    }
    row.push(new_list(actions, ids, 28.0));
    let strip = Strip {
        id: WidgetId::next(),
        row,
        menus,
        bounds: Rect::default(),
    };
    Box::new(ScrollRow::new(Box::new(strip)))
}

/// A list in the drop-down: the whole row picks it; "..." or a right click opens its menu.
struct ListRow {
    id: WidgetId,
    bounds: Rect,
    item: Button,
    more: Option<Button>,
    menu: Option<ActionId>,
}

impl Composite for ListRow {
    fn parts(&self) -> Vec<&dyn Widget> {
        let mut parts: Vec<&dyn Widget> = vec![&self.item];
        parts.extend(self.more.as_ref().map(|b| b as &dyn Widget));
        parts
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        let mut parts: Vec<&mut dyn Widget> = vec![&mut self.item];
        parts.extend(self.more.as_mut().map(|b| b as &mut dyn Widget));
        parts
    }
}

impl Widget for ListRow {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        self.item.measure(constraints)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.item.arrange(bounds);
        if let Some(more) = &mut self.more {
            let top = bounds.top + (bounds.height() - 24.0) / 2.0;
            more.arrange(Rect::from_xywh(bounds.right - 6.0 - 26.0, top, 24.0, 24.0));
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        self.paint_parts(ctx);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Event::MouseUp {
            button: MouseButton::Right,
            x,
            y,
            ..
        } = *event
            && self.bounds.contains(x, y)
            && let Some(menu) = self.menu
        {
            let mut response = EventResponse::HANDLED;
            response.clicked = Some(menu);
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

/// The drop-down button and the "+" beside it.
pub fn drop_down(chips: &[Chip], actions: &mut Actions, ids: &mut Ids) -> Box<dyn Widget> {
    actions.forget(Part::Switcher);
    let mut row = Stack::horizontal();
    if let Some(chip) = chips.iter().find(|c| c.selected).or(chips.first()) {
        let open = actions.add(Part::Switcher, Act::ListDropdown);
        let name = if chip.is_all { "All lists" } else { &chip.name };
        let parts = dot(chip, 8.0, 8.0)
            .into_iter()
            .chain([
                text(name, false, 8.0, true),
                text(chip.count.to_string(), true, 10.0, false),
                Piece::Icon {
                    glyph: '\u{E70D}',
                    size: 10.0,
                    width: 10.0,
                    secondary: true,
                },
            ])
            .collect();
        let button = Button::new(ButtonStyle::ListDropdown, open)
            .with_id(id_of(ids, i64::MIN + 1))
            .parts(parts)
            .name(format!("Lists: {name}, {} open", chip.count))
            .tooltip_text("Choose a list");
        row.push_flex(Box::new(button), 1.0);
    }
    let margin = Edges {
        left: 6.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };
    row.push_child(StackChild::fixed(new_list(actions, ids, 32.0)).with_margin(margin));
    Box::new(row)
}

/// The drop-down's menu: every list, a line, "New list".
pub fn list_menu(chips: &[Chip], actions: &mut Actions) -> Box<dyn Widget> {
    let mut lists = Stack::vertical();
    for chip in chips {
        let select = actions.add(Part::Popup, Act::send(&Command::SelectList { id: chip.id }));
        let name = if chip.is_all { "All lists" } else { &chip.name };
        let mut parts = vec![match dot(chip, 8.0, 10.0) {
            Some(dot) => dot,
            None => Piece::Dot {
                color: Color::default(),
                size: 8.0,
                gap: 10.0,
            },
        }];
        parts.push(text(name, false, 8.0, true));
        parts.push(text(chip.count.to_string(), true, 4.0, false));
        // The column of the "..." button.
        parts.push(Piece::Icon {
            glyph: ' ',
            size: 11.0,
            width: 28.0,
            secondary: true,
        });
        let item = Button::new(ButtonStyle::ListMenuItem, select)
            .parts(parts)
            .colors(colour(&chip.color), colour(&chip.color).with_alpha8(0x33))
            .selected(chip.selected)
            .name(chip.name.as_str())
            .group(1);
        let menu =
            (!chip.built_in).then(|| actions.add(Part::Popup, Act::Menu(menu_of(chip, true))));
        let more = menu.map(|menu| {
            Button::new(ButtonStyle::SmallIcon, menu)
                .icon('\u{E712}')
                .font_size(11.0)
                .size(Some(24.0), Some(24.0))
                .name("List options")
                .tooltip_text("List options")
        });
        lists.push(Box::new(ListRow {
            id: WidgetId::next(),
            bounds: Rect::default(),
            item,
            more,
            menu,
        }));
    }
    let mut all = Stack::vertical();
    all.push(Box::new(
        ScrollView::new(Box::new(lists)).with_max_height(264.0),
    ));
    all.push(Box::new(super::widgets::Line::new(6.0, 4.0)));
    let new = actions.add(Part::Popup, Act::send(&Command::CardNewList));
    all.push(Box::new(
        Button::new(ButtonStyle::ListMenuItem, new)
            .parts(vec![
                Piece::Icon {
                    glyph: '\u{E710}',
                    size: 11.0,
                    width: 18.0,
                    secondary: false,
                },
                text("New list", false, 0.0, false),
            ])
            .name("New list from menu")
            .group(1),
    ));
    Box::new(all)
}
