//! The inline edit form (`EditPanel` in `TaskRow.xaml`) and the due-date pop-up. Nothing is checked here: every change
//! goes to the brain, and errors come back in the message.

use std::cell::Cell;
use std::rc::Rc;

use ti_bridge::{Command, EditForm};
use ti_ui::controls::{
    BoxStyle, Button, ButtonStyle, EditCommand, Part as Piece, RoundCheck, TextBox,
};
use ti_ui::graphics::Rect;
use ti_ui::popup::{Calendar, Date, MenuList};
use ti_ui::text::{TextStyle, installed_font, measure_text};
use ti_ui::widget::{
    ActionId, Composite, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget,
    WidgetId,
};
use windows::Win32::Foundation::HWND;

use super::acts::{Act, Actions, Part};
use super::switcher::colour;

const VK_BACK: u32 = 0x08;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_UP: u32 = 0x26;
const VK_DOWN: u32 = 0x28;
/// The column of the field names.
const LABEL: f32 = 56.0;
const GAP: f32 = 10.0;

/// Where the keyboard should go once the next message is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Title,
    Step(usize),
    AddStep,
}

pub type Wanted = Rc<Cell<Option<Want>>>;

/// The action ids of one form; they are given back when it closes.
struct Ids {
    actions: Actions,
    list: Vec<ActionId>,
}

impl Ids {
    fn add(&mut self, act: Act) -> ActionId {
        let id = self.actions.add(Part::Rows, act);
        self.list.push(id);
        id
    }

    fn send(&mut self, command: &Command<'_>) -> ActionId {
        self.add(Act::send(command))
    }

    fn drop_one(&mut self, id: ActionId) {
        self.actions.remove(id);
        self.list.retain(|&i| i != id);
    }
}

impl Drop for Ids {
    fn drop(&mut self) {
        for &id in &self.list {
            self.actions.remove(id);
        }
    }
}

struct StepFields {
    check: RoundCheck,
    text: TextBox,
    remove: Button,
    on: [ActionId; 3],
}

pub struct Form {
    row: i64,
    ids: Ids,
    wanted: Wanted,
    pub title: TextBox,
    priority: Vec<Button>,
    chip_ids: Vec<ActionId>,
    notes: TextBox,
    steps: Vec<StepFields>,
    add_step: Button,
    date: Button,
    /// The chosen date and the heading of the steps, for a screen reader.
    said_date: super::widgets::Said,
    said_steps: super::widgets::Said,
    time: TextBox,
    clear: Button,
    repeats: Vec<Button>,
    lists: Vec<Button>,
    focus: Button,
    cancel: Button,
    save: Button,
    error: String,
    error_rect: Rect,
    day: Option<String>,
    /// Name and top left corner of each field.
    labels: Vec<(&'static str, f32, f32)>,
    on_title: ActionId,
    on_notes: ActionId,
    on_time: ActionId,
    on_menu: ActionId,
    on_date: ActionId,
    on_add: ActionId,
    /// What a key in the form asks for.
    on_key: ActionId,
}

fn chip(action: ActionId, text: &str, name: String, selected: bool) -> Button {
    Button::new(ButtonStyle::ChoiceChip, action)
        .label(text)
        .name(name)
        .selected(selected)
}

/// Keeps the keyboard on a chip that is made again.
fn keep(mut button: Button, old: Option<&Button>) -> Button {
    if let Some(old) = old {
        button = button.with_id(old.id());
    }
    button
}

fn set_if_other(text: &mut TextBox, value: &str) {
    if text.text() != value {
        text.set_text(value);
    }
}

fn label_style(color: ti_ui::graphics::Color) -> TextStyle {
    TextStyle::body(11.0, color)
        .with_semi_bold(true)
        .with_ellipsis(false)
}

impl Form {
    pub fn new(row: i64, actions: Actions, wanted: Wanted) -> Self {
        let mut ids = Ids {
            actions,
            list: Vec::new(),
        };
        let none = Act::All(Vec::new());
        let on_title = ids.add(none.clone());
        let on_notes = ids.add(none.clone());
        let on_time = ids.add(none.clone());
        let on_menu = ids.add(Act::EditMenu);
        let on_date = ids.add(none.clone());
        let on_add = ids.send(&Command::AddStep { after: None });
        let on_key = ids.add(none);
        let field = |name: &str, hint: &str, max, change| {
            TextBox::new(BoxStyle::Field, name, "")
                .hint(hint)
                .max_units(max)
                .on_change(change)
                .on_menu(on_menu)
        };
        let text_button = |style, action, text: &str, name: &str| {
            Button::new(style, action).label(text).name(name)
        };
        let clear = Button::new(ButtonStyle::Icon, ids.send(&Command::ClearDue))
            .icon('\u{E711}')
            .name("Clear due date")
            .tooltip_text("Clear due date");
        let focus = ids.send(&Command::SaveAndFocus { id: row });
        let cancel = ids.send(&Command::CancelEdit);
        let save = ids.send(&Command::SaveEdit);
        Self {
            row,
            wanted,
            title: field("Task title", "Task title", 500, on_title).font_size(14.0),
            priority: Vec::new(),
            chip_ids: Vec::new(),
            notes: field("Notes", "Add notes (optional)", 2000, on_notes).area(),
            steps: Vec::new(),
            add_step: text_button(ButtonStyle::Text, on_add, "Add a step", "Add a step")
                .padding(12.0)
                .size(None, Some(30.0)),
            said_date: super::widgets::Said::new(),
            said_steps: {
                let mut said = super::widgets::Said::new();
                said.set("Steps");
                said
            },
            date: Button::new(ButtonStyle::Text, on_date),
            time: field("Due time", "HH:mm", 5, on_time).size(Some(72.0), Some(34.0)),
            clear,
            repeats: Vec::new(),
            lists: Vec::new(),
            focus: text_button(
                ButtonStyle::Text,
                focus,
                "Start focus",
                "Start focus on this task",
            )
            .tooltip_text("Saves the task and starts a focus timer"),
            cancel: text_button(ButtonStyle::Text, cancel, "Cancel", "Cancel edit"),
            save: text_button(ButtonStyle::PrimaryText, save, "Save", "Save task"),
            error: String::new(),
            error_rect: Rect::default(),
            day: None,
            labels: Vec::new(),
            on_title,
            on_notes,
            on_time,
            on_menu,
            on_date,
            on_add,
            on_key,
            ids,
        }
    }

    pub fn update(&mut self, form: &EditForm, done: bool) {
        set_if_other(&mut self.title, &form.title);
        set_if_other(&mut self.notes, &form.notes);
        set_if_other(&mut self.time, &form.time);
        self.error.clone_from(&form.error);
        self.day.clone_from(&form.date);
        self.focus.set_enabled(!done);

        for id in std::mem::take(&mut self.chip_ids) {
            self.ids.drop_one(id);
        }
        let mut old = std::mem::take(&mut self.priority);
        for (i, name) in ["High", "Medium", "Low"].into_iter().enumerate() {
            let action = self.chip_action(&Command::SetEditPriority { priority: name });
            let button = chip(
                action,
                name,
                format!("Priority {name}"),
                form.priority == name,
            );
            self.priority.push(keep(button, old.get(i)));
        }
        old = std::mem::take(&mut self.repeats);
        for (i, repeat) in form.repeats.iter().enumerate() {
            let action = self.chip_action(&Command::SetEditRepeat { index: i as i32 });
            let button = chip(
                action,
                &repeat.label,
                format!("Repeat {}", repeat.label),
                repeat.selected,
            );
            self.repeats.push(keep(button, old.get(i)));
        }
        old = std::mem::take(&mut self.lists);
        for (i, list) in form.lists.iter().enumerate() {
            let action = self.chip_action(&Command::SetEditList { list: list.id });
            let button = Button::new(ButtonStyle::ChoiceChip, action)
                .parts(vec![
                    Piece::Dot {
                        color: colour(&list.color),
                        size: 6.0,
                        gap: 6.0,
                    },
                    Piece::text(list.name.as_str()),
                ])
                .name(format!("List {}", list.name))
                .selected(list.selected);
            self.lists.push(keep(button, old.get(i)));
        }

        self.said_date.set(&form.date_text);
        let date = Button::new(ButtonStyle::Text, self.on_date)
            .parts(vec![
                Piece::Icon {
                    glyph: '\u{E787}',
                    size: 12.0,
                    width: 20.0,
                    secondary: true,
                },
                Piece::text(form.date_text.as_str()),
            ])
            .padding(12.0)
            .size(None, Some(34.0))
            .regular()
            .name("Due date");
        self.date = date.with_id(self.date.id());

        // Steps are known by their place: a new one has no id yet.
        while self.steps.len() > form.steps.len() {
            if let Some(gone) = self.steps.pop() {
                for id in gone.on {
                    self.ids.drop_one(id);
                }
            }
        }
        while self.steps.len() < form.steps.len() {
            let none = Act::All(Vec::new());
            let on = [
                self.ids.add(none.clone()),
                self.ids.add(none.clone()),
                self.ids.add(none),
            ];
            self.steps.push(StepFields {
                check: RoundCheck::new(on[0], false, "Step done"),
                text: TextBox::new(BoxStyle::Field, "Step", "")
                    .hint("Step")
                    .max_units(200)
                    .on_change(on[1])
                    .on_menu(self.on_menu),
                remove: Button::new(ButtonStyle::Icon, on[2])
                    .icon('\u{E711}')
                    .name("Remove step")
                    .tooltip_text("Remove step"),
                on,
            });
        }
        for (i, (fields, step)) in self.steps.iter_mut().zip(&form.steps).enumerate() {
            let index = i as i32;
            fields.check.set_checked(step.done);
            set_if_other(&mut fields.text, &step.title);
            let a = &self.ids.actions;
            a.set(
                fields.on[0],
                Act::send(&Command::StepDraftDone {
                    index,
                    on: !step.done,
                }),
            );
            a.set(fields.on[2], Act::send(&Command::RemoveStep { index }));
        }
    }

    fn chip_action(&mut self, command: &Command<'_>) -> ActionId {
        let id = self.ids.send(command);
        self.chip_ids.push(id);
        id
    }

    /// The text of a box travels when it changes.
    fn note_typing(&mut self, clicked: Option<ActionId>) {
        let Some(clicked) = clicked else {
            return;
        };
        let field = [
            (self.on_title, "title", &self.title),
            (self.on_notes, "notes", &self.notes),
            (self.on_time, "time", &self.time),
        ]
        .into_iter()
        .find(|f| f.0 == clicked);
        if let Some((id, field, text)) = field {
            let act = Act::send(&Command::EditText {
                field,
                text: text.text(),
            });
            self.ids.actions.set(id, act);
            return;
        }
        if let Some((i, step)) = self
            .steps
            .iter()
            .enumerate()
            .find(|(_, s)| s.on[1] == clicked)
        {
            let act = Act::send(&Command::StepText {
                index: i as i32,
                text: step.text.text(),
            });
            self.ids.actions.set(clicked, act);
        } else if clicked == self.on_add {
            self.wanted.set(Some(Want::Step(self.steps.len())));
        } else if let Some(i) = self.steps.iter().position(|s| s.on[2] == clicked) {
            self.wanted.set(Some(before(i)));
        }
    }

    /// What a press asked for that the form answers itself: typing, and where the calendar goes.
    pub fn after(&mut self, response: &EventResponse) {
        if response.clicked == Some(self.on_date) {
            let date = self.day.as_deref().and_then(parse_day);
            self.ids
                .actions
                .set(self.on_date, Act::Calendar(self.date.bounds(), date));
        }
        self.note_typing(response.clicked);
    }

    fn step_of(&self, target: WidgetId) -> Option<usize> {
        self.steps.iter().position(|s| s.text.id() == target)
    }

    fn ask(&mut self, command: &Command<'_>) -> Option<EventResponse> {
        self.ids.actions.set(self.on_key, Act::send(command));
        let mut response = EventResponse::HANDLED;
        response.clicked = Some(self.on_key);
        Some(response)
    }

    /// Keys the form takes before the box with the keyboard does.
    pub fn preview_key(&mut self, target: WidgetId, event: &Event) -> Option<EventResponse> {
        let Event::KeyDown { vk, modifiers } = *event else {
            return None;
        };
        let plain = !modifiers.alt && !modifiers.ctrl && !modifiers.shift;
        if vk == VK_RETURN && plain && (target == self.title.id() || target == self.time.id()) {
            return self.ask(&Command::SaveEdit);
        }
        let i = self.step_of(target)?;
        let index = i as i32;
        match vk {
            VK_RETURN => {
                // An empty step plus Enter would pile up blank rows: stay put instead.
                if self.steps[i].text.text().trim().is_empty() {
                    return Some(EventResponse::HANDLED);
                }
                self.wanted.set(Some(Want::Step(i + 1)));
                self.ask(&Command::AddStep { after: Some(index) })
            }
            VK_BACK if self.steps[i].text.text().is_empty() => {
                self.wanted.set(Some(before(i)));
                self.ask(&Command::RemoveStep { index })
            }
            VK_UP | VK_DOWN if modifiers.alt => {
                let direction = if vk == VK_UP { -1 } else { 1 };
                let to = index + direction;
                if to < 0 || to as usize >= self.steps.len() {
                    return Some(EventResponse::HANDLED);
                }
                self.wanted.set(Some(Want::Step(to as usize)));
                self.ask(&Command::MoveStep { index, direction })
            }
            _ => None,
        }
    }

    /// Esc nobody else used closes the form.
    pub fn escape(&mut self, event: &Event) -> Option<EventResponse> {
        match *event {
            Event::KeyDown { vk: VK_ESCAPE, .. } => self.ask(&Command::CancelEdit),
            _ => None,
        }
    }

    pub fn want(&self, want: Want) -> WidgetId {
        match want {
            Want::Title => self.title.id(),
            Want::Step(i) => self
                .steps
                .get(i)
                .map_or_else(|| self.add_step.id(), |s| s.text.id()),
            Want::AddStep => self.add_step.id(),
        }
    }

    fn boxes(&mut self) -> impl Iterator<Item = &mut TextBox> {
        [&mut self.title, &mut self.notes, &mut self.time]
            .into_iter()
            .chain(self.steps.iter_mut().map(|s| &mut s.text))
    }

    /// The box a right click was in: the one with the pointer.
    pub fn box_at(&mut self, x: f32, y: f32) -> Option<WidgetId> {
        self.boxes()
            .find(|b| b.bounds().contains(x, y))
            .map(|b| b.id())
    }

    pub fn menu(
        &mut self,
        target: WidgetId,
        owner: Option<HWND>,
        ids: [ActionId; 3],
    ) -> Option<MenuList> {
        self.boxes()
            .find(|b| b.id() == target)
            .map(|b| b.menu(owner, ids))
    }

    /// Cut, copy or paste from the menu; what has to be sent if the text changed.
    pub fn edit(
        &mut self,
        target: WidgetId,
        command: EditCommand,
        owner: Option<HWND>,
    ) -> Option<Act> {
        let changed = self
            .boxes()
            .find(|b| b.id() == target)
            .is_some_and(|b| b.command(command, owner));
        if !changed {
            return None;
        }
        let change = [
            (self.title.id(), self.on_title),
            (self.notes.id(), self.on_notes),
            (self.time.id(), self.on_time),
        ]
        .into_iter()
        .chain(self.steps.iter().map(|s| (s.text.id(), s.on[1])))
        .find(|(id, _)| *id == target)?
        .1;
        self.note_typing(Some(change));
        self.ids.actions.get(change)
    }

    /// Lays everything out from `(x, y)` and returns the height.
    pub fn layout(&mut self, x: f32, y: f32, width: f32) -> f32 {
        let right = x + width;
        let field = x + LABEL;
        let across = (width - LABEL).max(1.0);
        let wide = |w: f32| Constraints {
            min_width: w,
            max_width: w,
            ..Constraints::UNBOUNDED
        };
        let loose = Constraints::UNBOUNDED;
        self.labels.clear();

        let mut at = y;
        let height = self.title.measure(wide(width)).height;
        self.title.arrange(Rect::from_xywh(x, at, width, height));
        at += height + GAP;

        self.labels.push(("Priority", x + 2.0, at + 7.0));
        let mut from = field;
        for button in &mut self.priority {
            let w = button.measure(loose).width;
            button.arrange(Rect::from_xywh(from, at, w, 28.0));
            from += w + 6.0;
        }
        at += 28.0 + GAP;

        self.labels.push(("Notes", x + 2.0, at + 8.0));
        let height = self.notes.measure(wide(across)).height;
        self.notes
            .arrange(Rect::from_xywh(field, at, across, height));
        at += height + GAP;

        self.labels.push(("Steps", x + 2.0, at + 7.0));
        self.said_steps
            .arrange(Rect::from_xywh(x + 2.0, at + 7.0, LABEL, 16.0));
        for step in &mut self.steps {
            let box_width = (across - 30.0 - 34.0).max(1.0);
            let height = step.text.measure(wide(box_width)).height.max(32.0);
            let middle = at + height / 2.0;
            step.check
                .arrange(Rect::from_xywh(field + 2.0, middle - 10.0, 20.0, 20.0));
            step.text
                .arrange(Rect::from_xywh(field + 30.0, at, box_width, height));
            step.remove
                .arrange(Rect::from_xywh(right - 32.0, middle - 16.0, 32.0, 32.0));
            at += height + 4.0;
        }
        let w = self.add_step.measure(loose).width;
        self.add_step.arrange(Rect::from_xywh(field, at, w, 30.0));
        at += 30.0 + GAP;

        self.labels.push(("Due", x + 2.0, at + 9.0));
        self.clear
            .arrange(Rect::from_xywh(right - 32.0, at + 1.0, 32.0, 32.0));
        let time = right - 34.0 - 72.0;
        self.time.arrange(Rect::from_xywh(time, at, 72.0, 34.0));
        let w = self.date.measure(loose).width.min(time - 8.0 - field);
        self.date.arrange(Rect::from_xywh(field, at, w, 34.0));
        self.said_date.arrange(Rect::from_xywh(field, at, w, 34.0));
        at += 34.0 + GAP;

        for (name, chips) in [("Repeat", &mut self.repeats), ("List", &mut self.lists)] {
            self.labels.push((name, x + 2.0, at + 7.0));
            let mut from = field;
            for button in chips.iter_mut() {
                let w = button.measure(loose).width;
                if from > field && from + w > right {
                    from = field;
                    at += 34.0;
                }
                button.arrange(Rect::from_xywh(from, at, w, 28.0));
                from += w + 6.0;
            }
            at += 34.0;
            if name == "Repeat" {
                at += GAP;
            }
        }

        if self.error.is_empty() {
            self.error_rect = Rect::default();
        } else {
            let style = TextStyle::body(12.0, ti_ui::graphics::Color::WHITE)
                .with_wrap(true)
                .with_ellipsis(false);
            let height = measure_text(&self.error, width - 2.0, 1000.0, &style).height;
            self.error_rect = Rect::from_xywh(x + 2.0, at, width - 2.0, height);
            at += height;
        }

        at += 4.0;
        let mut end = right;
        for button in [&mut self.save, &mut self.cancel, &mut self.focus] {
            let w = button.measure(loose).width;
            button.arrange(Rect::from_xywh(end - w, at, w, 32.0));
            end -= w + 8.0;
        }
        at + 32.0 + 2.0 - y
    }

    pub fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let theme = ctx.theme;
        let style = label_style(theme.text_tertiary);
        for &(name, x, y) in &self.labels {
            ctx.canvas
                .draw_text(name, Rect::from_xywh(x, y, LABEL, 16.0), &style);
        }
        if !self.error.is_empty() {
            let style = TextStyle::body(12.0, theme.overdue)
                .with_family(installed_font(&["Segoe UI Variable Text", "Segoe UI"]))
                .with_wrap(true)
                .with_ellipsis(false);
            ctx.canvas.draw_text(&self.error, self.error_rect, &style);
        }
        for part in self.parts() {
            part.paint(ctx);
        }
    }
}

/// The step before place `i`, or the button under the steps.
fn before(i: usize) -> Want {
    if i == 0 {
        Want::AddStep
    } else {
        Want::Step(i - 1)
    }
}

impl Form {
    /// Everything that can be clicked or focused, in the order Tab visits it.
    pub fn parts(&self) -> Vec<&dyn Widget> {
        let mut parts: Vec<&dyn Widget> = vec![&self.title];
        parts.extend(self.priority.iter().map(|b| b as &dyn Widget));
        parts.push(&self.notes);
        for step in &self.steps {
            parts.extend([&step.check as &dyn Widget, &step.text, &step.remove]);
        }
        parts.extend([
            &self.add_step as &dyn Widget,
            &self.date,
            &self.said_date,
            &self.said_steps,
            &self.time,
            &self.clear,
        ]);
        parts.extend(self.repeats.iter().map(|b| b as &dyn Widget));
        parts.extend(self.lists.iter().map(|b| b as &dyn Widget));
        parts.extend([&self.focus as &dyn Widget, &self.cancel, &self.save]);
        parts
    }

    pub fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        let mut parts: Vec<&mut dyn Widget> = vec![&mut self.title];
        parts.extend(self.priority.iter_mut().map(|b| b as &mut dyn Widget));
        parts.push(&mut self.notes);
        for step in &mut self.steps {
            parts.push(&mut step.check);
            parts.push(&mut step.text);
            parts.push(&mut step.remove);
        }
        parts.push(&mut self.add_step);
        parts.push(&mut self.date);
        parts.push(&mut self.said_date);
        parts.push(&mut self.said_steps);
        parts.push(&mut self.time);
        parts.push(&mut self.clear);
        parts.extend(self.repeats.iter_mut().map(|b| b as &mut dyn Widget));
        parts.extend(self.lists.iter_mut().map(|b| b as &mut dyn Widget));
        parts.push(&mut self.focus);
        parts.push(&mut self.cancel);
        parts.push(&mut self.save);
        parts
    }

    pub fn row(&self) -> i64 {
        self.row
    }

    pub fn is_menu(&self, clicked: ActionId) -> bool {
        clicked == self.on_menu
    }
}

/// `2026-12-30`.
pub fn parse_day(text: &str) -> Option<Date> {
    let mut parts = text.splitn(3, '-').map(str::parse::<u32>);
    let (year, month, day) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    ((1..=12).contains(&month) && (1..=31).contains(&day))
        .then(|| Date::new(year as i32, month, day))
}

pub fn format_day(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// The pop-up under the date button: three shortcuts over the calendar.
pub struct DatePopup {
    id: WidgetId,
    bounds: Rect,
    today: Button,
    tomorrow: Button,
    none: Button,
    pub calendar: Calendar,
}

/// The actions of the date pop-up: today, tomorrow, no date, a day in the calendar.
impl DatePopup {
    pub fn new(today: Date, selected: Option<Date>, ids: [ActionId; 4]) -> Self {
        let names = ti_win::locale::calendar_names();
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
            today: chip(ids[0], "Today", "Due today".into(), false),
            tomorrow: chip(ids[1], "Tomorrow", "Due tomorrow".into(), false),
            none: chip(ids[2], "No date", "No due date".into(), false),
            calendar: Calendar::new(names, today, selected, ids[3]),
        }
    }
}

impl Composite for DatePopup {
    fn parts(&self) -> Vec<&dyn Widget> {
        vec![&self.today, &self.tomorrow, &self.none, &self.calendar]
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        vec![
            &mut self.today,
            &mut self.tomorrow,
            &mut self.none,
            &mut self.calendar,
        ]
    }
}

impl Widget for DatePopup {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        let calendar = self.calendar.measure(Constraints::UNBOUNDED);
        let chips: f32 = [&mut self.today, &mut self.tomorrow, &mut self.none]
            .into_iter()
            .map(|b| b.measure(Constraints::UNBOUNDED).width)
            .sum();
        constraints.constrain(Size::new(calendar.width.max(chips), 36.0 + calendar.height))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let mut x = bounds.left;
        for button in [&mut self.today, &mut self.tomorrow, &mut self.none] {
            let w = button.measure(Constraints::UNBOUNDED).width;
            button.arrange(Rect::from_xywh(x, bounds.top, w, 28.0));
            x += w;
        }
        let size = self.calendar.measure(Constraints::UNBOUNDED);
        self.calendar.arrange(Rect::from_xywh(
            bounds.left,
            bounds.top + 36.0,
            size.width,
            size.height,
        ));
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        self.paint_parts(ctx);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_travels_as_year_month_day() {
        let date = parse_day("2026-03-07").expect("a day");
        assert_eq!(format_day(date), "2026-03-07");
        assert_eq!(parse_day("2026-13-01"), None);
        assert_eq!(parse_day("soon"), None);
    }

    #[test]
    fn what_goes_before_the_first_step_is_the_add_button() {
        assert_eq!(before(0), Want::AddStep);
        assert_eq!(before(2), Want::Step(1));
    }
}
