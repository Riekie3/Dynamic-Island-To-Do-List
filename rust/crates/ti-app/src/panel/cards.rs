//! The cards over the panel: new or rename list, delete list, "clear completed?" and This week. The brain says which one
//! is open; while one is, it is the only thing that can be pressed or focused. Markup: `PanelView.xaml`.

use std::any::Any;
use std::collections::HashMap;

use ti_bridge::{Card, Command, ConfirmCard, DeleteListCard, ListEditorCard, WeekCard};
use ti_ui::access::{AccessNode, Role};
use ti_ui::controls::{BoxStyle, Button, ButtonStyle, Part as Piece, TextBox};
use ti_ui::graphics::{Color, Rect};
use ti_ui::text::{TextAlign, TextStyle, installed_font, measure_text};
use ti_ui::theme::DISPLAY_FONTS;
use ti_ui::widget::{
    Composite, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};

use super::acts::{Act, Actions, Part};
use super::switcher::colour;

const VK_RETURN: u16 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const WIDTH: f32 = 348.0;
/// Padding 16 and the border.
const PAD: f32 = 17.0;
const INNER: f32 = WIDTH - PAD * 2.0;
/// `#8C000000`.
const DIM: Color = Color::new(0.0, 0.0, 0.0, 0.55);
/// The face on the week card.
pub const FACE: (f32, f32) = (105.0, 28.0);

#[derive(Clone, Copy)]
enum Ink {
    Primary,
    Secondary,
    Tertiary,
    Error,
}

/// Words on a card; a screen reader finds them too.
struct Words {
    id: WidgetId,
    text: String,
    /// What a screen reader hears, when that is not what is shown.
    name: String,
    size: f32,
    ink: Ink,
    display: bool,
    center: bool,
    bounds: Rect,
}

impl Words {
    fn style(&self, color: Color) -> TextStyle {
        let mut style = if self.display {
            TextStyle::display(self.size, color)
                .with_family(installed_font(&DISPLAY_FONTS))
                .with_semi_bold(true)
        } else {
            TextStyle::body(self.size, color)
        }
        .with_wrap(true)
        .with_ellipsis(false);
        if self.center {
            style = style.with_align(TextAlign::Center);
        }
        style
    }

    fn height(&self, width: f32) -> f32 {
        measure_text(&self.text, width, 1000.0, &self.style(Color::WHITE))
            .height
            .ceil()
    }
}

impl Widget for Words {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        Size::new(constraints.max_width, self.height(constraints.max_width))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let t = ctx.theme;
        let color = match self.ink {
            Ink::Primary => t.text_primary,
            Ink::Secondary => t.text_secondary,
            Ink::Tertiary => t.text_tertiary,
            Ink::Error => t.overdue,
        };
        ctx.canvas
            .draw_text(&self.text, self.bounds, &self.style(color));
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        out.push(AccessNode::new(
            self.id,
            Role::Label,
            self.name.as_str(),
            self.bounds,
        ));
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

/// One day of the week: the count over its bar, the letter under it.
struct Day {
    count: Words,
    letter: Words,
    height: f32,
    today: bool,
    bounds: Rect,
}

impl Widget for Day {
    fn id(&self) -> WidgetId {
        self.letter.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        Size::new(constraints.max_width, 124.0)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let letter = Rect::new(
            bounds.left,
            bounds.bottom - 16.0,
            bounds.right,
            bounds.bottom,
        );
        self.letter.arrange(letter);
        let bottom = letter.top - 4.0 - self.height - 3.0;
        self.count
            .arrange(Rect::new(bounds.left, bottom - 16.0, bounds.right, bottom));
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let accent = ctx.theme.accent;
        let color = if self.today {
            accent
        } else {
            accent.with_alpha(0.55)
        };
        let bottom = self.letter.bounds.top - 4.0;
        let middle = (self.bounds.left + self.bounds.right) / 2.0;
        let bar = Rect::from_xywh(middle - 12.0, bottom - self.height, 24.0, self.height);
        if self.height > 0.0 {
            ctx.canvas
                .fill_rounded_rect(bar, 6.0_f32.min(self.height / 2.0), color);
        }
        self.count.paint(ctx);
        self.letter.paint(ctx);
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        self.count.access(out);
        self.letter.access(out);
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

/// Which card is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Editor,
    Delete,
    Confirm,
    Week,
}

pub fn kind_of(card: Option<&Card>) -> Option<Kind> {
    let card = card?;
    if card.list_editor.is_some() {
        Some(Kind::Editor)
    } else if card.delete_list.is_some() {
        Some(Kind::Delete)
    } else if card.confirm.is_some() {
        Some(Kind::Confirm)
    } else if card.week.is_some() {
        Some(Kind::Week)
    } else {
        None
    }
}

pub struct Cards {
    id: WidgetId,
    bounds: Rect,
    kind: Option<Kind>,
    /// What is on the card, each with its place inside it.
    items: Vec<(Box<dyn Widget>, Rect)>,
    name: TextBox,
    /// The name box is part of the card at this place.
    name_at: Option<Rect>,
    /// The height of the card.
    height: f32,
    face_at: Option<Rect>,
    on_key: ti_ui::widget::ActionId,
    actions: Actions,
    /// The buttons keep their ids, so the keyboard stays where it was.
    ids: HashMap<String, WidgetId>,
    /// The control that gets the keyboard when the card opens.
    first: Option<WidgetId>,
    pub mascot: bool,
}

/// Lays items out from the top.
struct Flow<'a> {
    items: Vec<(Box<dyn Widget>, Rect)>,
    y: f32,
    actions: &'a mut Actions,
    ids: &'a mut HashMap<String, WidgetId>,
}

impl Flow<'_> {
    fn words(&mut self, text: &str, size: f32, ink: Ink, display: bool, center: bool, above: f32) {
        let words = words(text, size, ink, display, center);
        let height = words.height(INNER);
        self.y += above;
        let at = Rect::from_xywh(0.0, self.y, INNER, height);
        self.items.push((Box::new(words), at));
        self.y += height;
    }

    fn button(&mut self, style: ButtonStyle, command: &Command<'_>, key: &str) -> Button {
        let action = self.actions.add(Part::Card, Act::send(command));
        let id = *self
            .ids
            .entry(key.to_owned())
            .or_insert_with(WidgetId::next);
        Button::new(style, action).with_id(id)
    }

    fn put(&mut self, mut button: Button, x: f32, y: f32) -> (WidgetId, f32) {
        let size = button.measure(Constraints::UNBOUNDED);
        let id = button.id();
        let at = Rect::from_xywh(x, y, size.width, size.height);
        self.items.push((Box::new(button), at));
        (id, size.width)
    }

    /// Buttons side by side against the right edge, the last one outermost.
    fn row(&mut self, buttons: Vec<Button>, above: f32) -> Vec<WidgetId> {
        self.y += above;
        let mut widths = Vec::new();
        let mut total = -8.0;
        let mut buttons = buttons;
        for button in &mut buttons {
            let width = button.measure(Constraints::UNBOUNDED).width;
            widths.push(width);
            total += width + 8.0;
        }
        let mut x = INNER - total;
        let y = self.y;
        let mut ids = Vec::new();
        for (button, width) in buttons.into_iter().zip(widths) {
            ids.push(self.put(button, x, y).0);
            x += width + 8.0;
        }
        self.y += 32.0;
        ids
    }

    /// Chips that wrap, starting at `left`.
    fn wrap(&mut self, chips: Vec<Button>, left: f32) {
        let mut x = left;
        let mut any = false;
        for mut chip in chips {
            let width = chip.measure(Constraints::UNBOUNDED).width;
            if x > left && x + width > INNER {
                x = left;
                self.y += 34.0;
            }
            let y = self.y;
            self.put(chip, x, y);
            x += width + 6.0;
            any = true;
        }
        if any {
            self.y += 34.0;
        }
    }
}

fn words(text: &str, size: f32, ink: Ink, display: bool, center: bool) -> Words {
    Words {
        id: WidgetId::next(),
        text: text.to_owned(),
        name: text.to_owned(),
        size,
        ink,
        display,
        center,
        bounds: Rect::default(),
    }
}

impl Cards {
    pub fn new(actions: &mut Actions) -> Self {
        let name = TextBox::new(BoxStyle::Field, "List name", "")
            .hint("List name")
            .max_units(40)
            .on_change(actions.add(Part::Header, Act::ListNameTyped))
            .on_preview_key(
                VK_RETURN,
                false,
                actions.add(Part::Header, Act::send(&Command::SaveListEditor)),
            )
            .on_menu(actions.add(Part::Header, Act::EditMenu));
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
            kind: None,
            items: Vec::new(),
            name,
            name_at: None,
            height: 0.0,
            face_at: None,
            on_key: actions.add(Part::Header, Act::send(&Command::CancelOverlay)),
            actions: actions.clone(),
            ids: HashMap::new(),
            first: None,
            mascot: true,
        }
    }

    pub fn open(&self) -> bool {
        self.kind.is_some()
    }

    pub fn name_text(&self) -> &str {
        self.name.text()
    }

    pub fn is_name(&self, id: WidgetId) -> bool {
        self.name.id() == id
    }

    pub fn name_box(&mut self) -> &mut TextBox {
        &mut self.name
    }

    /// The control to focus, once, when a card has just opened.
    pub fn take_first(&mut self) -> Option<WidgetId> {
        self.first.take()
    }

    pub fn update(&mut self, card: Option<&Card>) {
        let kind = kind_of(card);
        let new = kind != self.kind;
        self.kind = kind;
        let mut actions = self.actions.clone();
        actions.forget(Part::Card);
        self.items.clear();
        self.name_at = None;
        self.face_at = None;
        self.height = 0.0;
        if new {
            self.ids.clear();
            self.first = None;
        }
        let Some(card) = card else {
            return;
        };
        let mut ids = std::mem::take(&mut self.ids);
        let mut flow = Flow {
            items: Vec::new(),
            y: 0.0,
            actions: &mut actions,
            ids: &mut ids,
        };
        let first = if let Some(card) = &card.list_editor {
            Some(self.editor(&mut flow, card, new))
        } else if let Some(card) = &card.delete_list {
            Some(delete(&mut flow, card))
        } else if let Some(card) = &card.confirm {
            Some(confirm(&mut flow, card))
        } else {
            card.week.as_ref().map(|card| self.week(&mut flow, card))
        };
        self.height = flow.y + PAD * 2.0;
        self.items = flow.items;
        self.ids = ids;
        if new {
            self.first = first;
        }
    }

    fn editor(&mut self, flow: &mut Flow<'_>, card: &ListEditorCard, new: bool) -> WidgetId {
        flow.words(&card.title, 18.0, Ink::Primary, true, false, 0.0);
        if new || self.name.text() != card.name {
            self.name.set_text(&card.name);
            if new {
                self.name.select_all();
            }
        }
        flow.y += 12.0;
        let height = self
            .name
            .measure(Constraints {
                min_width: INNER,
                max_width: INNER,
                ..Constraints::UNBOUNDED
            })
            .height;
        self.name_at = Some(Rect::from_xywh(0.0, flow.y, INNER, height));
        flow.y += height + 12.0;
        let mut x = 0.0;
        for swatch in &card.swatches {
            let color = colour(&swatch.color);
            let button = flow
                .button(
                    ButtonStyle::Swatch,
                    &Command::PickSwatch {
                        color: &swatch.color,
                    },
                    &swatch.color,
                )
                .colors(color, color)
                .selected(swatch.selected)
                .name(format!("Colour {}", swatch.color));
            let y = flow.y;
            flow.put(button, x, y);
            x += 36.0;
        }
        flow.y += 28.0;
        if !card.error.is_empty() {
            flow.words(&card.error, 12.0, Ink::Error, false, false, 10.0);
        }
        let cancel = flow
            .button(ButtonStyle::Text, &Command::CancelOverlay, "cancel")
            .label("Cancel")
            .name("Cancel list");
        let save = flow
            .button(ButtonStyle::PrimaryText, &Command::SaveListEditor, "save")
            .label(card.confirm.as_str())
            .name("Save list");
        flow.row(vec![cancel, save], 16.0);
        self.name.id()
    }

    fn week(&mut self, flow: &mut Flow<'_>, card: &WeekCard) -> WidgetId {
        if self.mascot {
            self.face_at = Some(Rect::from_xywh((INNER - FACE.0) / 2.0, 0.0, FACE.0, FACE.1));
            flow.y = FACE.1;
        }
        flow.y += 10.0;
        let top = flow.y;
        for (command, glyph, name, x, enabled) in [
            (
                Command::WeekEarlier,
                '\u{E76B}',
                "Earlier week",
                0.0,
                card.can_go_earlier,
            ),
            (
                Command::WeekLater,
                '\u{E76C}',
                "Later week",
                INNER - 32.0,
                card.can_go_later,
            ),
        ] {
            let mut arrow = flow
                .button(ButtonStyle::Icon, &command, name)
                .icon(glyph)
                .name(name)
                .tooltip_text(name);
            arrow.set_enabled(enabled);
            flow.put(arrow, x, top + 4.0);
        }
        flow.words(&card.title, 18.0, Ink::Primary, true, true, 0.0);
        flow.words(&card.range, 12.0, Ink::Tertiary, false, true, 0.0);
        flow.words(&card.headline, 14.0, Ink::Primary, false, true, 10.0);
        flow.y += 14.0;
        let each = INNER / card.bars.len().max(1) as f32;
        for (i, bar) in card.bars.iter().enumerate() {
            let count = words(&bar.count.to_string(), 12.0, Ink::Secondary, false, true);
            let mut letter = words(&bar.letter, 12.0, Ink::Tertiary, false, true);
            letter.name.clone_from(&bar.label);
            let day = Day {
                count,
                letter,
                height: bar.height as f32,
                today: bar.today,
                bounds: Rect::default(),
            };
            let at = Rect::from_xywh(each * i as f32, flow.y, each, 124.0);
            flow.items.push((Box::new(day), at));
        }
        flow.y += 124.0;
        for (line, above) in [(&card.streak, 12.0), (&card.focus, 4.0)] {
            if let Some(line) = line {
                flow.words(line, 13.0, Ink::Primary, false, false, above);
            }
        }
        if let Some(note) = &card.note {
            flow.words(note, 12.0, Ink::Tertiary, false, false, 10.0);
        }
        let close = flow
            .button(ButtonStyle::PrimaryText, &Command::CloseWeek, "close")
            .label("Close")
            .name("Close summary");
        flow.row(vec![close], 16.0)[0]
    }

    fn card(&self) -> Rect {
        let b = self.bounds;
        Rect::from_xywh(
            b.left + ((b.width() - WIDTH) / 2.0).floor(),
            b.top + ((b.height() - self.height) / 2.0).floor().max(0.0),
            WIDTH,
            self.height,
        )
    }

    /// The height the panel needs for the card.
    pub fn needed(&self) -> f32 {
        if self.open() { self.height + 16.0 } else { 0.0 }
    }

    pub fn face_slot(&self) -> Option<Rect> {
        let card = self.card();
        self.face_at.map(|f| {
            Rect::from_xywh(
                card.left + PAD + f.left,
                card.top + PAD + f.top,
                f.width(),
                f.height(),
            )
        })
    }
}

fn delete(flow: &mut Flow<'_>, card: &DeleteListCard) -> WidgetId {
    flow.words(&card.question, 18.0, Ink::Primary, true, false, 0.0);
    if card.has_tasks {
        flow.y += 12.0;
        let move_to = flow
            .button(ButtonStyle::ChoiceChip, &Command::ChooseMove, "move")
            .label(card.move_text.as_str())
            .selected(card.move_tasks)
            .name("Move the tasks to another list");
        let y = flow.y;
        flow.put(move_to, 0.0, y);
        flow.y += 34.0;
        let targets = card
            .targets
            .iter()
            .map(|t| {
                flow.button(
                    ButtonStyle::ChoiceChip,
                    &Command::ChooseTarget { id: t.id },
                    &format!("to{}", t.id),
                )
                .parts(vec![
                    Piece::Dot {
                        color: colour(&t.color),
                        size: 6.0,
                        gap: 6.0,
                    },
                    Piece::text(t.name.as_str()),
                ])
                .selected(t.selected)
                .name(format!("Move to {}", t.name))
            })
            .collect();
        flow.wrap(targets, 12.0);
        flow.y += 2.0;
        let all = flow
            .button(ButtonStyle::ChoiceChip, &Command::ChooseDelete, "all")
            .label(card.delete_text.as_str())
            .selected(card.delete_tasks)
            .name("Delete the list and its tasks");
        let y = flow.y;
        flow.put(all, 0.0, y);
        flow.y += 28.0;
    } else {
        flow.words(
            "This list has no tasks.",
            13.0,
            Ink::Secondary,
            false,
            false,
            8.0,
        );
    }
    flow.words(
        "A backup is made first.",
        12.0,
        Ink::Tertiary,
        false,
        false,
        6.0,
    );
    let cancel = flow
        .button(ButtonStyle::Text, &Command::CancelOverlay, "cancel")
        .label("Cancel")
        .name("Cancel delete list");
    let delete = flow
        .button(
            ButtonStyle::DangerText,
            &Command::ConfirmDeleteList,
            "delete",
        )
        .label("Delete list")
        .name("Delete list now");
    flow.row(vec![cancel, delete], 14.0)[0]
}

fn confirm(flow: &mut Flow<'_>, card: &ConfirmCard) -> WidgetId {
    flow.words(&card.title, 18.0, Ink::Primary, true, false, 0.0);
    flow.words(&card.message, 13.0, Ink::Secondary, false, false, 8.0);
    let no = flow
        .button(ButtonStyle::Text, &Command::ConfirmNo, "no")
        .label(card.cancel.as_str())
        .name(card.cancel.as_str());
    let (style, name) = if card.danger {
        (ButtonStyle::DangerText, "Confirm")
    } else {
        (ButtonStyle::PrimaryText, card.confirm.as_str())
    };
    let yes = flow
        .button(style, &Command::ConfirmYes, "yes")
        .label(card.confirm.as_str())
        .name(name);
    flow.row(vec![no, yes], 16.0)[0]
}

impl Composite for Cards {
    fn parts(&self) -> Vec<&dyn Widget> {
        let mut parts: Vec<&dyn Widget> = self.items.iter().map(|(w, _)| w.as_ref()).collect();
        if self.name_at.is_some() {
            // Tab goes from the name to the colours.
            parts.insert(1.min(parts.len()), &self.name);
        }
        parts
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        let mut parts: Vec<&mut dyn Widget> = Vec::new();
        for (widget, _) in &mut self.items {
            parts.push(widget.as_mut());
        }
        if self.name_at.is_some() {
            parts.insert(1.min(parts.len()), &mut self.name);
        }
        parts
    }
}

impl Widget for Cards {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        Size::new(constraints.max_width, self.needed())
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let card = self.card();
        let place = |r: Rect| {
            Rect::from_xywh(
                card.left + PAD + r.left,
                card.top + PAD + r.top,
                r.width(),
                r.height(),
            )
        };
        for (widget, at) in &mut self.items {
            widget.arrange(place(*at));
        }
        if let Some(at) = self.name_at {
            self.name.arrange(place(at));
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        if !self.open() {
            return;
        }
        let theme = ctx.theme;
        ctx.canvas.fill_rect(self.bounds, DIM);
        let card = self.card();
        ctx.canvas.fill_rounded_rect(card, 16.0, theme.stroke);
        let inside = Rect::new(
            card.left + 1.0,
            card.top + 1.0,
            card.right - 1.0,
            card.bottom - 1.0,
        );
        ctx.canvas.fill_rounded_rect(inside, 15.0, theme.surface);
        self.paint_parts(ctx);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if !self.open() {
            return EventResponse::default();
        }
        self.event_parts(event, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        let response = self.dispatch_parts(target, event, ctx)?;
        // Esc nobody else used closes the card.
        if !response.handled && matches!(event, Event::KeyDown { vk: VK_ESCAPE, .. }) {
            let mut close = EventResponse::HANDLED;
            close.clicked = Some(self.on_key);
            return Some(close);
        }
        Some(response)
    }
}
