//! The task list: `TaskRow.xaml` while viewing, and the empty state.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ti_bridge::{Command, Empty, Row};
use ti_ui::access::{AccessNode, Role};
use ti_ui::controls::{Button, ButtonStyle, PriorityChip, RoundCheck};
use ti_ui::graphics::{Canvas, Color, Rect, Transform2D};
use ti_ui::text::{
    TextAlign, TextLayout, TextStyle, installed_font, measure_text, utf16_to_byte_index,
};
use ti_ui::theme::{ICON_FONTS, Theme};
use ti_ui::widget::{
    Composite, Constraints, Event, EventCtx, EventResponse, FocusStop, PaintCtx, RowSource,
    SCROLL_GUTTER, Size, VirtualList, Widget, WidgetId,
};
use ti_ui::window::{CursorKind, MouseButton};

use super::acts::{Act, Actions, Part, entry};
use super::form::{Form, Want, Wanted};

const VK_F2: u32 = 0x71;
const VK_DELETE: u32 = 0x2E;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
/// A 12 px line.
const SMALL: f32 = 16.0;
const HEADING: f32 = 25.0;

/// How a row is moving: fading, sliding, shrinking, its line appearing and its tick growing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMotion {
    pub alpha: f32,
    pub dx: f32,
    pub dy: f32,
    pub scale_y: f32,
    /// The strikethrough's opacity, while it is fading in.
    pub strike: Option<f32>,
}

impl Default for RowMotion {
    fn default() -> Self {
        Self {
            alpha: 1.0,
            dx: 0.0,
            dy: 0.0,
            scale_y: 1.0,
            strike: None,
        }
    }
}

pub type Motions = Rc<RefCell<HashMap<i64, RowMotion>>>;

/// What the rows are built from.
#[derive(Default)]
pub struct Source {
    pub keys: Vec<i64>,
    pub data: HashMap<i64, Row>,
    pub compact: bool,
    pub can_reorder: bool,
    pub actions: Actions,
    pub motions: Motions,
    pub wanted: Wanted,
}

impl RowSource<i64> for Source {
    fn keys(&self) -> &[i64] {
        &self.keys
    }

    fn build(&mut self, key: i64) -> Box<dyn Widget> {
        let mut row = TaskRow::new(key, self.actions.clone(), self.motions.clone());
        row.wanted = self.wanted.clone();
        if let Some(data) = self.data.get(&key) {
            row.update(data, self.compact, self.can_reorder);
        }
        Box::new(row)
    }
}

fn text(size: f32, color: Color) -> TextStyle {
    TextStyle::body(size, color)
        .with_vertical_center(true)
        .with_ellipsis(false)
}

fn icon(size: f32, color: Color) -> TextStyle {
    text(size, color).with_family(installed_font(&ICON_FONTS))
}

fn width_of(value: &str, size: f32) -> f32 {
    measure_text(value, 2000.0, SMALL, &text(size, Color::WHITE))
        .width
        .ceil()
}

/// The "2/5" that unfolds the steps.
struct StepsLabel {
    id: WidgetId,
    label: String,
    bounds: Rect,
}

impl Widget for StepsLabel {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let width = 4.0 + 11.0 + 4.0 + width_of(&self.label, 12.0) + 4.0;
        constraints.constrain(Size::new(width, SMALL))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let b = self.bounds;
        let color = ctx.theme.text_secondary;
        let glyph = Rect::new(b.left + 4.0, b.top + 1.0, b.left + 17.0, b.bottom + 1.0);
        ctx.canvas.draw_text("\u{E73A}", glyph, &icon(11.0, color));
        let at = Rect::new(b.left + 19.0, b.top, b.right, b.bottom);
        ctx.canvas.draw_text(&self.label, at, &text(12.0, color));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A wrapped text with its highlighted parts, ready to draw.
#[derive(Default)]
struct Block {
    layout: Option<TextLayout>,
    marks: Vec<Rect>,
    /// One rectangle per line, for striking through.
    lines: Vec<Rect>,
    at: (f32, f32),
    height: f32,
}

impl Block {
    fn new(value: &str, marks: &[ti_bridge::Range], size: f32, width: f32) -> Self {
        let style = TextStyle::body(size, Color::WHITE)
            .with_wrap(true)
            .with_ellipsis(false);
        let Ok(mut layout) = TextLayout::new(value, width.max(1.0), 10_000.0, &style) else {
            return Self::default();
        };
        for mark in marks {
            layout.set_semi_bold(mark.start as u32, mark.length as u32);
        }
        let marks = marks
            .iter()
            .flat_map(|m| {
                let from = utf16_to_byte_index(value, m.start as u32);
                let to = utf16_to_byte_index(value, (m.start + m.length) as u32);
                layout.selection_rects(from, to)
            })
            .collect();
        let lines = layout.selection_rects(0, value.len());
        let height = layout.measure().height;
        Self {
            layout: Some(layout),
            marks,
            lines,
            at: (0.0, 0.0),
            height,
        }
    }

    fn paint(&self, canvas: &mut Canvas<'_>, color: Color, accent: Color) {
        let Some(layout) = &self.layout else {
            return;
        };
        let (x, y) = self.at;
        canvas.draw_text_layout(layout, x, y, color, 0.0);
        for mark in &self.marks {
            let clip = Rect::new(x + mark.left, y + mark.top, x + mark.right, y + mark.bottom);
            canvas.with_clip_rect(clip, |c| c.draw_text_layout(layout, x, y, accent, 0.0));
        }
    }

    /// A line through the middle of every line of the text.
    fn strike(&self, canvas: &mut Canvas<'_>, color: Color) {
        let (x, y) = self.at;
        for line in &self.lines {
            let middle = y + (line.top + line.bottom) / 2.0;
            let at = Rect::new(x + line.left, middle - 0.75, x + line.right, middle + 0.75);
            canvas.fill_rect(at, color);
        }
    }
}

struct StepPart {
    id: i64,
    check: RoundCheck,
    action: ti_ui::widget::ActionId,
    title: Block,
    done: bool,
}

pub struct TaskRow {
    key: i64,
    id: WidgetId,
    heading_id: WidgetId,
    /// The list, due and snooze lines, for screen readers.
    line_ids: [WidgetId; 4],
    bounds: Rect,
    card: Rect,
    data: Row,
    compact: bool,
    can_reorder: bool,
    check: RoundCheck,
    edit: Button,
    delete: Button,
    toggle: Option<Button>,
    chip: PriorityChip,
    title: Block,
    steps: Vec<StepPart>,
    actions: Actions,
    motions: Motions,
    pub form: Option<Box<Form>>,
    wanted: Wanted,
    on_check: ti_ui::widget::ActionId,
    on_edit: ti_ui::widget::ActionId,
    on_delete: ti_ui::widget::ActionId,
    on_toggle: ti_ui::widget::ActionId,
    on_menu: ti_ui::widget::ActionId,
    /// F2, Delete and the arrows.
    on_key: ti_ui::widget::ActionId,
}

impl TaskRow {
    fn new(key: i64, actions: Actions, motions: Motions) -> Self {
        let add = || actions.add(Part::Rows, Act::All(Vec::new()));
        let (on_check, on_edit, on_delete) = (add(), add(), add());
        let (on_toggle, on_menu, on_key) = (add(), add(), add());
        let icon_button = |action, glyph, name: &str, tip: &str| {
            Button::new(ButtonStyle::Icon, action)
                .icon(glyph)
                .name(name)
                .tooltip_text(tip)
        };
        Self {
            key,
            id: WidgetId::next(),
            heading_id: WidgetId::next(),
            line_ids: std::array::from_fn(|_| WidgetId::next()),
            bounds: Rect::default(),
            card: Rect::default(),
            data: Row::default(),
            compact: false,
            can_reorder: false,
            check: RoundCheck::new(on_check, false, ""),
            edit: icon_button(on_edit, '\u{E70F}', "Edit task", "Edit (F2)"),
            delete: icon_button(on_delete, '\u{E74D}', "Delete task", "Delete (Del)"),
            toggle: None,
            chip: PriorityChip::new("Medium"),
            title: Block::default(),
            steps: Vec::new(),
            actions,
            motions,
            form: None,
            wanted: Wanted::default(),
            on_check,
            on_edit,
            on_delete,
            on_toggle,
            on_menu,
            on_key,
        }
    }

    pub fn update(&mut self, data: &Row, compact: bool, can_reorder: bool) {
        let id = self.key;
        self.data = data.clone();
        self.compact = compact;
        self.can_reorder = can_reorder;
        self.check.set_checked(data.done);
        self.check.set_name(data.title.clone());
        self.chip.set(data.priority.clone());
        let a = &self.actions;
        a.set(
            self.on_check,
            Act::send(&Command::Tick { id, on: !data.done }),
        );
        let begin = Act::send(&Command::BeginEdit { id });
        let delete = Act::send(&Command::Delete { id });
        a.set(self.on_edit, begin.clone());
        a.set(self.on_delete, delete.clone());
        a.set(self.on_toggle, Act::send(&Command::ToggleSteps { id }));
        let mut focus = entry("Start focus", Act::send(&Command::StartFocus { id }));
        if let Some(focus) = &mut focus {
            focus.enabled = !data.done;
        }
        a.set(
            self.on_menu,
            Act::Menu(vec![entry("Edit", begin), focus, entry("Delete", delete)]),
        );
        if !data.has_steps {
            self.toggle = None;
        } else {
            let label = StepsLabel {
                id: WidgetId::next(),
                label: data.steps_label.clone(),
                bounds: Rect::default(),
            };
            let kept = self.toggle.as_ref().map(Widget::id);
            let mut button = Button::new(ButtonStyle::Bare, self.on_toggle)
                .child(Box::new(label))
                .name(data.steps_name.clone())
                .tooltip_text("Show or hide the steps (Right and Left arrow)");
            if let Some(kept) = kept {
                button = button.with_id(kept);
            }
            self.toggle = Some(button);
        }
        match &data.edit {
            Some(edit) => {
                if self.form.is_none() {
                    self.wanted.set(Some(Want::Title));
                }
                let form = self.form.get_or_insert_with(|| {
                    Box::new(Form::new(id, self.actions.clone(), self.wanted.clone()))
                });
                form.update(edit, data.done);
            }
            None => self.form = None,
        }
        let shown = if data.expanded {
            data.steps.as_slice()
        } else {
            &[]
        };
        let mut old = std::mem::take(&mut self.steps);
        for step in shown {
            let mut part = match old.iter().position(|p| p.id == step.id) {
                Some(i) => old.swap_remove(i),
                None => {
                    let action = a.add(Part::Rows, Act::All(Vec::new()));
                    StepPart {
                        id: step.id,
                        check: RoundCheck::new(action, false, "").with_size(16.0),
                        action,
                        title: Block::default(),
                        done: false,
                    }
                }
            };
            part.done = step.done;
            part.check.set_checked(step.done);
            part.check.set_name(step.title.clone());
            a.set(
                part.action,
                Act::send(&Command::TickStep {
                    id,
                    step: step.id,
                    on: !step.done,
                }),
            );
            self.steps.push(part);
        }
        for gone in old {
            a.remove(gone.action);
        }
    }

    /// The size of the tick mark, while it is growing.
    pub fn set_mark(&mut self, mark: f32) {
        self.check.mark = mark;
    }

    fn motion(&self) -> RowMotion {
        self.motions
            .borrow()
            .get(&self.key)
            .copied()
            .unwrap_or_default()
    }

    fn mine(&self, id: Option<WidgetId>) -> bool {
        let Some(id) = id else {
            return false;
        };
        id == self.id || self.parts().iter().any(|p| p.id() == id)
    }

    /// The height of the lines beside the check, the title's included.
    fn stack_height(&self) -> f32 {
        let d = &self.data;
        let mut height = self.title.height;
        for shown in [d.show_meta, d.due.is_some(), d.snooze.is_some()] {
            if shown {
                height += 2.0 + SMALL;
            }
        }
        if !self.steps.is_empty() {
            let steps: f32 = self
                .steps
                .iter()
                .map(|s| s.title.height.max(16.0) + 4.0)
                .sum();
            height += 4.0 + steps + 2.0;
        }
        height
    }

    fn heading(&self) -> f32 {
        if self.data.heading.is_empty() {
            0.0
        } else {
            HEADING
        }
    }

    fn layout_texts(&mut self, width: f32) {
        let chip = self.chip.measure(Constraints::UNBOUNDED).width;
        // Card padding 10 and 6, check 20 + 12, the two buttons 4 + 64.
        let beside = (width - 10.0 - 32.0 - chip - 68.0 - 6.0).max(20.0);
        self.title = Block::new(&self.data.title, &self.data.marks, 14.0, beside);
        let steps = if self.data.expanded {
            self.data.steps.as_slice()
        } else {
            &[]
        };
        for (part, step) in self.steps.iter_mut().zip(steps) {
            part.title = Block::new(&step.title, &step.marks, 13.0, (beside - 24.0).min(260.0));
        }
    }

    fn paint_texts(&self, canvas: &mut Canvas<'_>, theme: &Theme, motion: RowMotion) {
        let d = &self.data;
        let color = if d.done {
            theme.text_secondary
        } else {
            theme.text_primary
        };
        self.title.paint(canvas, color, theme.accent);
        let strike = motion.strike.unwrap_or(if d.done { 1.0 } else { 0.0 });
        if strike > 0.0 {
            let s = theme.text_secondary;
            self.title
                .strike(canvas, Color::new(s.r, s.g, s.b, s.a * strike));
        }
        let x = self.title.at.0;
        let mut y = self.title.at.1 + self.title.height;
        let line = |y: f32, from: f32, width: f32| Rect::from_xywh(from, y, width + 2.0, SMALL);
        if d.show_meta {
            y += 2.0;
            if d.show_list {
                canvas.fill_ellipse(
                    x + 3.0,
                    y + SMALL / 2.0,
                    3.0,
                    3.0,
                    super::switcher::colour(&d.list_color),
                );
                let width = width_of(&d.list_name, 12.0);
                canvas.draw_text(
                    &d.list_name,
                    line(y, x + 11.0, width),
                    &text(12.0, theme.text_secondary),
                );
            }
            y += SMALL;
        }
        let secondary = theme.text_secondary;
        if let Some(due) = &d.due {
            y += 2.0;
            let color = if d.overdue { theme.overdue } else { secondary };
            canvas.draw_text("\u{E823}", line(y + 1.0, x, 11.0), &icon(11.0, color));
            let width = width_of(due, 12.0);
            canvas.draw_text(due, line(y, x + 15.0, width), &text(12.0, color));
            if let Some(repeat) = &d.repeat {
                let from = x + 15.0 + width + 8.0;
                canvas.draw_text("\u{E8EE}", line(y + 1.0, from, 11.0), &icon(11.0, color));
                let width = width_of(repeat, 12.0);
                canvas.draw_text(repeat, line(y, from + 15.0, width), &text(12.0, color));
            }
            y += SMALL;
        }
        if let Some(snooze) = &d.snooze {
            y += 2.0;
            let width = width_of(snooze, 12.0);
            canvas.draw_text(snooze, line(y, x, width), &text(12.0, secondary));
        }
    }
}

impl Drop for TaskRow {
    fn drop(&mut self) {
        for id in [
            self.on_check,
            self.on_edit,
            self.on_delete,
            self.on_toggle,
            self.on_menu,
            self.on_key,
        ] {
            self.actions.remove(id);
        }
        for step in &self.steps {
            self.actions.remove(step.action);
        }
    }
}

impl Composite for TaskRow {
    fn parts(&self) -> Vec<&dyn Widget> {
        if let Some(form) = &self.form {
            return form.parts();
        }
        let mut parts: Vec<&dyn Widget> = vec![&self.check];
        if let Some(toggle) = &self.toggle {
            parts.push(toggle);
        }
        parts.extend(self.steps.iter().map(|s| &s.check as &dyn Widget));
        parts.extend([&self.edit as &dyn Widget, &self.delete]);
        parts
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        if let Some(form) = &mut self.form {
            return form.parts_mut();
        }
        let mut parts: Vec<&mut dyn Widget> = vec![&mut self.check];
        if let Some(toggle) = &mut self.toggle {
            parts.push(toggle);
        }
        parts.extend(
            self.steps
                .iter_mut()
                .map(|s| &mut s.check as &mut dyn Widget),
        );
        parts.push(&mut self.edit);
        parts.push(&mut self.delete);
        parts
    }
}

impl Widget for TaskRow {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let width = constraints.max_width;
        if let Some(form) = &mut self.form {
            // Card padding 10 and 6, the form's own margin 4 right and 2 above and below.
            let height = form.layout(0.0, 0.0, width - 20.0);
            return Size::new(width, self.heading() + height + 20.0 + 4.0);
        }
        self.layout_texts(width);
        let smallest = if self.compact { 38.0 } else { 52.0 };
        // The hidden buttons keep their place, so a row is never lower than they are.
        // WPF rounds the lines down to whole units.
        let content = self.stack_height().floor().max(32.0);
        let card = (content + 16.0).max(smallest);
        Size::new(width, self.heading() + card + 4.0)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let card = Rect::new(
            bounds.left,
            bounds.top + self.heading(),
            bounds.right,
            bounds.bottom - 4.0,
        );
        self.card = card;
        if let Some(form) = &mut self.form {
            form.layout(card.left + 10.0, card.top + 10.0, card.width() - 20.0);
            return;
        }
        let middle = (card.top + card.bottom) / 2.0;
        self.check
            .arrange(Rect::from_xywh(card.left + 10.0, middle - 10.0, 20.0, 20.0));
        let right = card.right - 6.0;
        self.delete
            .arrange(Rect::from_xywh(right - 32.0, middle - 16.0, 32.0, 32.0));
        self.edit
            .arrange(Rect::from_xywh(right - 64.0, middle - 16.0, 32.0, 32.0));
        let chip = self.chip.measure(Constraints::UNBOUNDED);
        self.chip.arrange(Rect::from_xywh(
            right - 68.0 - chip.width,
            middle - chip.height / 2.0,
            chip.width,
            chip.height,
        ));
        let x = card.left + 42.0;
        let mut y = middle - self.stack_height() / 2.0;
        self.title.at = (x, y);
        y += self.title.height;
        let d = &self.data;
        if d.show_meta {
            y += 2.0;
            let from = if d.show_list {
                x + 11.0 + width_of(&d.list_name, 12.0) + 10.0
            } else {
                x
            };
            if let Some(toggle) = &mut self.toggle {
                let size = toggle.measure(Constraints::UNBOUNDED);
                toggle.arrange(Rect::from_xywh(from - 4.0, y, size.width, SMALL));
            }
            y += SMALL;
        }
        for shown in [d.due.is_some(), d.snooze.is_some()] {
            if shown {
                y += 2.0 + SMALL;
            }
        }
        y += 4.0;
        for step in &mut self.steps {
            let height = step.title.height.max(16.0);
            y += 2.0;
            step.check
                .arrange(Rect::from_xywh(x, y + height / 2.0 - 8.0, 16.0, 16.0));
            step.title.at = (x + 24.0, y + (height - step.title.height) / 2.0);
            y += height + 2.0;
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let motion = self.motion();
        if motion.alpha <= 0.0 {
            return;
        }
        let theme = ctx.theme;
        let hot = self.mine(ctx.hovered) || self.mine(ctx.focused);
        let PaintCtx {
            canvas,
            theme: _,
            focused,
            hovered,
            window_focused,
            keyboard,
            disabled,
        } = ctx;
        let draw = |canvas: &mut Canvas<'_>| {
            let b = self.bounds;
            if !self.data.heading.is_empty() {
                let at = Rect::new(b.left + 10.0, b.top + 6.0, b.right, b.top + 21.0);
                let style = text(11.0, theme.text_tertiary).with_semi_bold(true);
                canvas.draw_text(&self.data.heading, at, &style);
            }
            if hot || self.form.is_some() {
                canvas.fill_rounded_rect(self.card, 12.0, theme.surface_raised);
            }
            if let Some(form) = &self.form {
                form.paint(&mut PaintCtx {
                    canvas,
                    theme,
                    focused: *focused,
                    hovered: *hovered,
                    window_focused: *window_focused,
                    keyboard: *keyboard,
                    disabled: *disabled,
                });
                return;
            }
            self.paint_texts(canvas, theme, motion);
            let mut inner = PaintCtx {
                canvas,
                theme,
                focused: *focused,
                hovered: *hovered,
                window_focused: *window_focused,
                keyboard: *keyboard,
                disabled: *disabled,
            };
            self.check.paint(&mut inner);
            self.chip.paint(&mut inner);
            if let Some(toggle) = &self.toggle {
                toggle.paint(&mut inner);
            }
            for step in &self.steps {
                step.check.paint(&mut inner);
                let color = if step.done {
                    theme.text_secondary
                } else {
                    theme.text_primary
                };
                step.title.paint(inner.canvas, color, theme.accent);
                if step.done {
                    step.title.strike(inner.canvas, theme.text_secondary);
                }
            }
            if hot {
                self.edit.paint(&mut inner);
                self.delete.paint(&mut inner);
            }
        };
        if motion == RowMotion::default() {
            draw(canvas);
            return;
        }
        let b = self.bounds;
        let around = Rect::new(b.left - 48.0, b.top - 8.0, b.right + 48.0, b.bottom + 8.0);
        let place = Transform2D::scale(1.0, motion.scale_y).then(Transform2D::translate(
            motion.dx,
            b.top * (1.0 - motion.scale_y) + motion.dy,
        ));
        canvas.with_opacity_layer(motion.alpha, around, |c| c.with_transform(place, draw));
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        if !self.data.heading.is_empty() {
            let b = self.bounds;
            let at = Rect::new(b.left, b.top, b.right, b.top + self.heading());
            out.push(AccessNode::new(
                self.heading_id,
                Role::Label,
                self.data.heading.as_str(),
                at,
            ));
        }
        if self.form.is_some() {
            self.access_parts(out);
            return;
        }
        let (x, y) = self.title.at;
        let title = Rect::new(x, y, self.card.right, y + self.title.height);
        out.push(AccessNode::new(
            self.id,
            Role::Label,
            self.data.title.as_str(),
            title,
        ));
        let d = &self.data;
        let lines = [
            (d.show_meta && d.show_list).then_some(d.list_name.as_str()),
            d.due.as_deref(),
            d.due.as_ref().and(d.repeat.as_deref()),
            d.snooze.as_deref(),
        ];
        for (id, line) in self.line_ids.into_iter().zip(lines) {
            if let Some(line) = line {
                out.push(AccessNode::new(id, Role::Label, line, title));
            }
        }
        self.access_parts(out);
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.bounds
            .contains(x, y)
            .then(|| self.hit_parts(x, y).unwrap_or(self.id))
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        self.cursor_parts(x, y)
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.tooltip_parts(x, y)
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        self.focusable_parts(out);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if self.form.is_some() {
            return self.form_event(event, ctx);
        }
        if let Event::MouseUp {
            button: MouseButton::Right,
            x,
            y,
            ..
        } = *event
            && self.card.contains(x, y)
        {
            let mut response = EventResponse::HANDLED;
            response.clicked = Some(self.on_menu);
            return response;
        }
        let response = self.event_parts(event, ctx);
        // The pointer moving on or off a row shows and hides its buttons.
        if matches!(event, Event::MouseMove { .. }) && !response.handled {
            return response.with_repaint();
        }
        response
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        if let Some(form) = &mut self.form
            && form.parts().iter().any(|p| p.id() == target)
            && let Some(response) = form.preview_key(target, event)
        {
            return Some(response);
        }
        let mut response = self.dispatch_parts(target, event, ctx)?;
        if let Some(form) = &mut self.form {
            form.after(&response);
            if !response.handled
                && let Some(escape) = form.escape(event)
            {
                response = escape;
            }
            return Some(response);
        }
        let Event::KeyDown { vk, modifiers } = *event else {
            return Some(response);
        };
        if response.handled {
            return Some(response);
        }
        let id = self.key;
        let plain = !modifiers.alt && !modifiers.ctrl && !modifiers.shift;
        let command = match vk {
            VK_F2 => Command::BeginEdit { id },
            VK_DELETE => Command::Delete { id },
            VK_LEFT | VK_RIGHT if plain && self.data.has_steps => Command::SetStepsExpanded {
                id,
                on: vk == VK_RIGHT,
            },
            VK_UP | VK_DOWN if modifiers.alt && self.can_reorder => Command::StepTask {
                id,
                direction: if vk == VK_UP { -1 } else { 1 },
            },
            _ => return Some(response),
        };
        self.actions.set(self.on_key, Act::send(&command));
        let mut response = EventResponse::HANDLED;
        response.clicked = Some(self.on_key);
        Some(response)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl TaskRow {
    /// Pointer events of the open form.
    fn form_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        let mut response = self.event_parts(event, ctx);
        let Some(form) = &mut self.form else {
            return response;
        };
        // A right click in a box: its cut, copy and paste.
        if let Event::MouseUp {
            button: MouseButton::Right,
            x,
            y,
            ..
        } = *event
            && response.clicked.is_some_and(|c| form.is_menu(c))
            && let Some(target) = form.box_at(x, y)
        {
            let menu = self
                .actions
                .add(Part::Popup, Act::RowMenu(form.row(), target));
            response.clicked = Some(menu);
            return response;
        }
        form.after(&response);
        response
    }
}

/// 7. Empty state: `Margin="0,22,0,24"`, a 44 px circle and two lines.
const EMPTY: f32 = 137.0;

/// The list, or what stands there when there is nothing to show.
pub struct ListArea {
    bounds: Rect,
    pub list: VirtualList<i64, Source>,
    pub empty: Empty,
}

impl ListArea {
    pub fn new(actions: Actions, motions: Motions, wanted: Wanted) -> Self {
        let source = Source {
            actions,
            motions,
            wanted,
            ..Source::default()
        };
        Self {
            bounds: Rect::default(),
            list: VirtualList::new(source, 56.0),
            empty: Empty::default(),
        }
    }

    /// Takes over the rows of a new message; rows already built are brought up to date in place.
    pub fn update(&mut self, rows: &[Row], empty: Empty, can_reorder: bool) {
        self.empty = empty;
        let source = self.list.source_mut();
        source.can_reorder = can_reorder;
        source.keys = rows.iter().map(|r| r.id).collect();
        source.data = rows.iter().map(|r| (r.id, r.clone())).collect();
        let compact = source.compact;
        for row in rows {
            if let Some(widget) = self.list.row_mut(row.id)
                && let Some(widget) = widget.as_any_mut().downcast_mut::<TaskRow>()
            {
                widget.update(row, compact, can_reorder);
            }
        }
    }

    pub fn set_compact(&mut self, compact: bool) {
        let source = self.list.source_mut();
        if std::mem::replace(&mut source.compact, compact) == compact {
            return;
        }
        for id in source.keys.clone() {
            self.list.rebuild(id);
        }
    }

    fn nothing(&self) -> bool {
        self.list.source().keys.is_empty()
    }

    /// The list is wider than the panel's content by the room of its scroll bar.
    fn wide(bounds: Rect) -> Rect {
        Rect::new(
            bounds.left,
            bounds.top,
            bounds.right + SCROLL_GUTTER,
            bounds.bottom,
        )
    }
}

impl Widget for ListArea {
    fn id(&self) -> WidgetId {
        self.list.id()
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let width = constraints.max_width;
        if self.nothing() {
            let height = if self.empty.title.is_empty() {
                0.0
            } else {
                EMPTY
            };
            return Size::new(width, height.min(constraints.max_height));
        }
        let wide = width + SCROLL_GUTTER;
        let size = self.list.measure(Constraints {
            min_width: wide,
            max_width: wide,
            ..constraints
        });
        Size::new(width, size.height)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.list.arrange(Self::wide(bounds));
    }

    fn bounds(&self) -> Rect {
        Self::wide(self.bounds)
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        if !self.nothing() {
            self.list.paint(ctx);
            return;
        }
        let (b, theme) = (self.bounds, ctx.theme);
        if self.empty.title.is_empty() || b.height() < EMPTY - 1.0 {
            return;
        }
        let centre = (b.left + b.right) / 2.0;
        let circle = Rect::from_xywh(centre - 22.0, b.top + 22.0, 44.0, 44.0);
        ctx.canvas
            .fill_rounded_rect(circle, 22.0, theme.accent_soft);
        let tick = icon(20.0, theme.accent).with_align(TextAlign::Center);
        ctx.canvas.draw_text("\u{E73E}", circle, &tick);
        let title = text(14.0, theme.text_primary)
            .with_semi_bold(true)
            .with_align(TextAlign::Center);
        let at = Rect::new(b.left, circle.bottom + 10.0, b.right, circle.bottom + 29.0);
        ctx.canvas.draw_text(&self.empty.title, at, &title);
        let hint = text(12.0, theme.text_secondary).with_align(TextAlign::Center);
        let at = Rect::new(b.left, at.bottom + 2.0, b.right, at.bottom + 18.0);
        ctx.canvas.draw_text(&self.empty.hint, at, &hint);
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        self.list.access(out);
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.list.hit_test(x, y)
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        self.list.cursor(x, y)
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.list.tooltip(x, y)
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        self.list.collect_focusable(out);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        self.list.on_event(event, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.list.dispatch_to(target, event, ctx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
