//! The open panel: a widget tree built once and brought up to date from each `panel` message. It talks to nobody:
//! what the user does comes out as [`Act`]s.

pub mod acts;
mod bottom;
mod cards;
mod drag;
mod drag_view;
mod form;
mod keys;
mod quick;
mod root;
mod rows;
mod switcher;
pub use switcher::colour;
mod widgets;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ti_bridge::{Command, Panel};
use ti_ui::access::Action;
use ti_ui::anim::Ease;
use ti_ui::controls::EditCommand;
use ti_ui::graphics::{Canvas, Color, Transform2D};
use ti_ui::theme::Theme;
use ti_ui::widget::{Constraints, Event, Widget, WidgetHost, WidgetId};
use ti_ui::window::{CursorKind, WindowContext};
use windows::Win32::Foundation::HWND;

pub use acts::Act;
pub use root::{MAX_HEIGHT, WIDTH};

use acts::{Actions, Part, entry, named};
use form::{Want, Wanted};
use root::Root;
use rows::{ListArea, Motions, RowMotion, TaskRow};

pub use form::{DatePopup, format_day};

use crate::island::expressions::Reaction;
use crate::island::face::FaceRig;

/// The header face is the island's face at this size.
const FACE_SCALE: f32 = 28.0 / crate::island::face::FRAME.1;

/// A row on the move.
#[derive(Clone, Copy)]
enum Move {
    Enter,
    /// The strikethrough and the tick, when the user ticks a task.
    Tick,
    /// The brain waits for `leave_done` with this token.
    Leave {
        delete: bool,
        token: i32,
    },
}

#[derive(Default, Clone, Copy)]
struct Timing {
    reduced: bool,
    fast: Duration,
    normal: Duration,
}

pub struct PanelView {
    motions: Motions,
    wanted: Wanted,
    moving: HashMap<i64, (Move, Instant)>,
    timing: Timing,
    host: WidgetHost,
    actions: Actions,
    chip_ids: switcher::Ids,
    data: Panel,
    pub face: FaceRig,
    /// The face on the This week card.
    week_face: FaceRig,
    /// Where the keyboard was before a card opened.
    before_card: Option<WidgetId>,
    drag: Option<drag::Drag>,
    /// The setting that lets Esc close things.
    collapse_on_escape: bool,
    /// The slides of the rows or chips that make room, by place in the group.
    slides: ti_ui::anim::Animator,
    slide_ids: Vec<i64>,
    chip_shifts: drag::Shifts,
    /// The setting "Lists at the top": a drop-down instead of chips.
    drop_down: bool,
}

fn more_menu() -> Act {
    Act::Menu(vec![
        named("This week…", "This week", Act::send(&Command::OpenWeek)),
        named(
            "Clear completed…",
            "Clear completed",
            Act::send(&Command::ClearCompleted),
        ),
        named("Settings…", "Settings", Act::Settings),
        entry("Exit TaskIsland", Act::Exit),
    ])
}

/// Borrows the host only, so the caller can go on using the panel's other fields.
fn root_of(host: &mut WidgetHost) -> &mut Root {
    // `PanelView::new` makes the host with a `Root`, and nothing replaces it.
    host.root_mut()
        .as_any_mut()
        .downcast_mut()
        .expect("the panel's root")
}

impl PanelView {
    pub fn new() -> Self {
        let mut actions = Actions::default();
        let motions = Motions::default();
        let wanted = Wanted::default();
        let list = ListArea::new(actions.clone(), motions.clone(), wanted.clone());
        let root = Root::new(&mut actions, more_menu(), list);
        let mut face = FaceRig::new();
        face.show(Reaction::Neutral, false, None, false, Instant::now());
        let mut week_face = FaceRig::new();
        week_face.show(Reaction::Neutral, false, None, false, Instant::now());
        Self {
            host: WidgetHost::new(Box::new(root)),
            actions,
            chip_ids: switcher::Ids::new(),
            data: Panel::default(),
            face,
            week_face,
            before_card: None,
            drag: None,
            collapse_on_escape: true,
            slides: ti_ui::anim::Animator::new(),
            slide_ids: Vec::new(),
            chip_shifts: drag::Shifts::default(),
            drop_down: false,
            motions,
            wanted,
            moving: HashMap::new(),
            timing: Timing::default(),
        }
    }

    fn root(&mut self) -> &mut Root {
        root_of(&mut self.host)
    }

    pub fn set_motion(&mut self, reduced: bool, fast: Duration, normal: Duration) {
        self.timing = Timing {
            reduced,
            fast,
            normal,
        };
    }

    pub fn set_look(&mut self, mascot: bool, drop_down: bool, compact: bool, theme: &Theme) {
        self.root().mascot = mascot;
        self.root().list.set_compact(compact);
        if self.drop_down != drop_down {
            self.drop_down = drop_down;
            self.build_switcher(theme);
        }
    }

    fn build_switcher(&mut self, theme: &Theme) {
        let Self {
            data,
            actions,
            chip_ids,
            drop_down,
            ..
        } = self;
        let switcher = if *drop_down {
            switcher::drop_down(&data.chips, actions, chip_ids)
        } else {
            switcher::chips(
                &data.chips,
                theme.accent,
                actions,
                chip_ids,
                &self.chip_shifts,
            )
        };
        self.root().switcher = switcher;
    }

    /// Brings the widgets up to date with a new message.
    pub fn update(&mut self, panel: Panel, theme: &Theme) {
        let chips_changed = self.data.chips.len() != panel.chips.len()
            || self
                .data
                .chips
                .iter()
                .zip(&panel.chips)
                .any(|(a, b)| !same_chip(a, b));
        let ticked: Vec<i64> = panel
            .rows
            .iter()
            .filter(|r| r.done && self.data.rows.iter().any(|o| o.id == r.id && !o.done))
            .map(|r| r.id)
            .collect();
        let arriving: Vec<i64> = panel
            .rows
            .iter()
            .filter(|r| r.play_enter)
            .map(|r| r.id)
            .collect();
        // Other rows or lists than the drag started with end it.
        let same = |a: &Panel, b: &Panel| {
            a.rows.iter().map(|r| r.id).eq(b.rows.iter().map(|r| r.id))
                && a.chips
                    .iter()
                    .map(|c| c.id)
                    .eq(b.chips.iter().map(|c| c.id))
                && b.card.is_none()
        };
        if !same(&self.data, &panel) {
            self.cancel_drag();
        }
        self.data = panel;
        // A row that is gone, or came back after leaving, is at rest again.
        let rows = &self.data.rows;
        self.moving.retain(|id, _| rows.iter().any(|r| r.id == *id));
        let moving = &self.moving;
        self.motions
            .borrow_mut()
            .retain(|id, _| moving.contains_key(id));
        if !self.timing.reduced {
            let now = Instant::now();
            for (ids, how) in [(arriving, Move::Enter), (ticked, Move::Tick)] {
                for id in ids {
                    self.moving.insert(id, (how, now));
                }
            }
        }
        let normal = if self.timing.reduced {
            std::time::Duration::ZERO
        } else {
            self.timing.normal
        };
        let root = root_of(&mut self.host);
        root.bottom.update(
            &self.data.bars,
            &self.data.footer,
            &self.data.filter,
            self.data.search.on,
            normal,
            Instant::now(),
        );
        // A search that ended leaves an empty box behind.
        if !self.data.search.on {
            root.find.text.set_text("");
        }
        self.update_card(theme);
        let outstanding = self.data.header.outstanding;
        let searching = self.data.search.on;
        let root = self.root();
        root.outstanding = outstanding;
        root.searching = searching;
        if chips_changed {
            self.build_switcher(theme);
        }
        self.build_quick();
        let editing = self.editing();
        self.root().list.list.pin(editing);
        let rows = std::mem::take(&mut self.data.rows);
        let (empty, reorder) = (
            self.data.empty.clone().unwrap_or_default(),
            self.data.scope.can_reorder,
        );
        self.root().list.update(&rows, empty, reorder);
        self.data.rows = rows;
        self.apply_motion(Instant::now());
    }

    /// The brain wants this row to slide away before it goes. False: there is nothing to see, answer at once.
    pub fn leave(&mut self, id: i64, delete: bool, token: i32) -> bool {
        if self.timing.reduced || !self.data.rows.iter().any(|r| r.id == id) {
            return false;
        }
        let how = Move::Leave { delete, token };
        self.moving.insert(id, (how, Instant::now()));
        true
    }

    /// The panel closes: every row still leaving has left.
    pub fn finish_leaving(&mut self) -> Vec<Act> {
        let acts = self
            .moving
            .values()
            .filter_map(|(how, _)| match how {
                Move::Leave { token, .. } => Some(left(*token)),
                _ => None,
            })
            .collect();
        self.moving.clear();
        self.motions.borrow_mut().clear();
        acts
    }

    /// Puts every moving row where it is now; returns what the finished ones ask for.
    fn apply_motion(&mut self, now: Instant) -> Vec<Act> {
        let timing = self.timing;
        let mut acts = Vec::new();
        let mut marks = Vec::new();
        let mut motions = self.motions.borrow_mut();
        self.moving.retain(|&id, &mut (how, start)| {
            let part = |length: Duration| {
                if length.is_zero() {
                    return 1.0;
                }
                (now.duration_since(start).as_secs_f64() / length.as_secs_f64()).min(1.0)
            };
            let mut motion = RowMotion::default();
            let done = match how {
                Move::Enter => {
                    let t = Ease::Decelerate.sample(part(timing.normal)) as f32;
                    motion.alpha = t;
                    motion.dy = -8.0 * (1.0 - t);
                    t >= 1.0
                }
                Move::Tick => {
                    let t = Ease::Decelerate.sample(part(timing.normal)) as f32;
                    let m = Ease::Decelerate.sample(part(timing.fast)) as f32;
                    motion.strike = Some(t);
                    marks.push((id, 0.6 + 0.4 * m));
                    t >= 1.0 && m >= 1.0
                }
                Move::Leave { delete, .. } => {
                    let length = Duration::from_millis(if delete { 180 } else { 220 });
                    let t = Ease::Accelerate.sample(part(length)) as f32;
                    motion.alpha = 1.0 - t;
                    if delete {
                        motion.scale_y = 1.0 - 0.4 * t;
                    } else {
                        motion.dx = 48.0 * t;
                    }
                    t >= 1.0
                }
            };
            if let (true, Move::Leave { token, .. }) = (done, how) {
                // It stays out of sight until the next message drops it.
                acts.push(left(token));
                motions.insert(id, motion);
            } else if done {
                motions.remove(&id);
            } else {
                motions.insert(id, motion);
            }
            !done
        });
        drop(motions);
        for (id, mark) in marks {
            if let Some(row) = self.root().list.list.row_mut(id)
                && let Some(row) = row.as_any_mut().downcast_mut::<TaskRow>()
            {
                row.set_mark(mark);
            }
        }
        acts
    }

    fn build_quick(&mut self) {
        let lists = self
            .data
            .chips
            .iter()
            .filter(|c| !c.built_in)
            .map(|c| (c.id, c.name.clone()))
            .collect();
        let look = quick::Look {
            quick: &self.data.quick_add,
            typed_date: self.data.typed_date.as_deref(),
            lists,
        };
        let root = root_of(&mut self.host);
        root.quick.update(&look, &mut self.actions);
    }

    /// Puts the keyboard in the add box, as opening the panel does.
    pub fn focus_quick_add(&mut self, theme: &Theme) {
        let id = self.root().quick.text.id();
        self.host.set_focus(Some(id), None, theme);
    }

    /// The box refused an empty task.
    pub fn shake(&mut self) {
        self.root().quick.shake(Instant::now());
    }

    pub fn needs_frames(&mut self) -> bool {
        self.dragging()
            || !self.moving.is_empty()
            || self.face.needs_frames()
            || self.root().quick.needs_frames()
            || self.root().bottom.needs_frames()
            || self.week_face.needs_frames()
    }

    /// Returns what a finished movement asks for.
    pub fn tick(&mut self, now: Instant) -> Vec<Act> {
        self.tick_drag(now);
        self.face.tick(now);
        self.week_face.tick(now);
        self.root().quick.tick(now);
        self.root().bottom.tick(now);
        self.apply_motion(now)
    }

    /// Cut, copy or paste in the add box.
    pub fn edit_menu(&mut self, owner: Option<HWND>) -> ti_ui::popup::MenuList {
        self.actions.forget(Part::Popup);
        let ids = [EditCommand::Cut, EditCommand::Copy, EditCommand::Paste]
            .map(|c| self.actions.add(Part::Popup, Act::Edit(c)));
        self.root().quick.text.menu(owner, ids)
    }

    /// Returns what follows from a change the menu made.
    pub fn edit(&mut self, command: EditCommand, owner: Option<HWND>) -> Option<Act> {
        let text = &mut self.root().quick.text;
        text.command(command, owner).then(|| typed(text.text()))
    }

    /// Lays the panel out and says how high it is.
    pub fn layout(&mut self, limit: f32) -> f32 {
        let size = self.host.measure(Constraints {
            min_width: WIDTH,
            max_width: WIDTH,
            max_height: limit,
            ..Constraints::UNBOUNDED
        });
        let all = ti_ui::graphics::Rect::from_xywh(0.0, 0.0, WIDTH, size.height);
        self.host.layout(all);
        size.height
    }

    /// Dev only, for pictures.
    pub fn first_list(&self) -> Option<i64> {
        self.data.chips.iter().find(|c| !c.built_in).map(|c| c.id)
    }

    /// Dev only, for pictures.
    pub fn first_row(&self) -> Option<i64> {
        self.data.rows.first().map(|r| r.id)
    }

    /// `Ctrl+F` and the magnifier: the keyboard goes to the search box, everything in it selected.
    pub fn focus_search(&mut self, theme: &Theme) {
        let search = &mut self.root().find.text;
        search.select_all();
        let id = search.id();
        self.host.set_focus(Some(id), None, theme);
    }

    /// Opens, changes or closes the card over the panel, moving the keyboard with it.
    fn update_card(&mut self, theme: &Theme) {
        let card = self.data.card.clone();
        let was = self.root().cards.open();
        let week_was = self.root().cards.face_slot().is_some();
        let focused = self.host.focused();
        let mascot = self.root().mascot;
        self.root().cards.mascot = mascot;
        self.root().cards.update(card.as_ref());
        let open = self.root().cards.open();
        if !was && open {
            self.before_card = focused;
        }
        if let Some(week) = card.as_ref().and_then(|c| c.week.as_ref())
            && !week_was
        {
            let reaction = if week.excited {
                Reaction::Excited
            } else {
                Reaction::Happy
            };
            let reduced = self.timing.reduced;
            self.week_face
                .show(reaction, true, None, reduced, Instant::now());
        }
        if let Some(first) = self.root().cards.take_first() {
            self.host.set_focus(Some(first), None, theme);
        } else if was && !open {
            let back = self.before_card.take();
            self.host.set_focus(back, None, theme);
        }
    }

    /// The row whose edit form is open.
    /// Someone is typing or a card or the edit form is open: the panel must not close by itself.
    pub fn busy(&mut self) -> bool {
        self.data.card.is_some()
            || self.editing().is_some()
            || !self.root().quick.text.text().is_empty()
    }

    /// The colour of a list, as its chip has it.
    pub fn list_colour(&self, id: i64) -> Option<Color> {
        let chip = self.data.chips.iter().find(|c| c.id == id && !c.built_in)?;
        Some(colour(&chip.color))
    }

    fn editing(&self) -> Option<i64> {
        self.data
            .rows
            .iter()
            .find(|r| r.edit.is_some())
            .map(|r| r.id)
    }

    fn task_row(&mut self, id: i64) -> Option<&mut TaskRow> {
        self.root()
            .list
            .list
            .row_mut(id)?
            .as_any_mut()
            .downcast_mut()
    }

    /// After a layout: the keyboard goes where the form asked, and that row comes into view.
    pub fn place_focus(&mut self, theme: &Theme) -> bool {
        let Some(row) = self.editing() else {
            return false;
        };
        let Some(want) = self.wanted.get() else {
            return false;
        };
        self.root().list.list.scroll_into_view(row);
        let Some(form) = self.task_row(row).and_then(|r| r.form.as_mut()) else {
            return false;
        };
        let target = form.want(want);
        if want == Want::Title {
            form.title.select_all();
        }
        self.wanted.set(None);
        self.host.set_focus(Some(target), None, theme);
        true
    }

    /// The menu of a box in an edit form.
    pub fn row_menu(
        &mut self,
        row: i64,
        target: WidgetId,
        owner: Option<HWND>,
    ) -> Option<ti_ui::popup::MenuList> {
        self.actions.forget(Part::Popup);
        let ids = [EditCommand::Cut, EditCommand::Copy, EditCommand::Paste]
            .map(|c| self.actions.add(Part::Popup, Act::RowEdit(row, target, c)));
        self.task_row(row)?.form.as_mut()?.menu(target, owner, ids)
    }

    pub fn row_edit(
        &mut self,
        row: i64,
        target: WidgetId,
        command: EditCommand,
        owner: Option<HWND>,
    ) -> Option<Act> {
        self.task_row(row)?
            .form
            .as_mut()?
            .edit(target, command, owner)
    }

    /// The content of the due-date pop-up.
    pub fn date_popup(&mut self, date: Option<ti_ui::popup::Date>) -> DatePopup {
        self.actions.forget(Part::Popup);
        let (year, month, day) = ti_win::locale::today();
        let today = ti_ui::popup::Date::new(year, month, day);
        let actions = &self.actions;
        let set = |date: ti_ui::popup::Date| {
            let day = format_day(date);
            Act::send(&Command::SetEditDate { date: Some(&day) })
        };
        let ids = [
            set(today),
            set(today.add_days(1)),
            Act::send(&Command::ClearDue),
            Act::PickDay,
        ]
        .map(|act| actions.add(Part::Popup, act));
        DatePopup::new(today, date, ids)
    }

    /// Paints at the panel's own origin.
    pub fn paint(&mut self, canvas: &mut Canvas<'_>, theme: &Theme) {
        self.host.paint(canvas, theme);
        let root = self.root();
        let root_covered = root.cards.open();
        if root.mascot {
            let slot = root.face_slot();
            // The rig's own pill starts at (4, 4).
            let place = Transform2D::scale(FACE_SCALE, FACE_SCALE).then(Transform2D::translate(
                slot.left - 4.0 * FACE_SCALE,
                slot.top - 4.0 * FACE_SCALE,
            ));
            // Behind a card the header face is dimmed like the rest.
            if root_covered {
                let around = slot;
                canvas.with_opacity_layer(0.45, around, |c| {
                    c.with_transform(place, widgets::face_shell);
                });
                self.face.draw(canvas, place, 0.45);
            } else {
                canvas.with_transform(place, widgets::face_shell);
                self.face.draw(canvas, place, 1.0);
            }
        }
        let week = self.root().cards.face_slot();
        if let Some(slot) = week {
            let place = Transform2D::scale(FACE_SCALE, FACE_SCALE).then(Transform2D::translate(
                slot.left - 4.0 * FACE_SCALE,
                slot.top - 4.0 * FACE_SCALE,
            ));
            canvas.with_transform(place, widgets::face_shell);
            self.week_face.draw(canvas, place, 1.0);
        }
        self.paint_drag(canvas, theme);
    }

    /// One input event, in the panel's own coordinates. Returns whether to repaint and what was asked for.
    pub fn event(
        &mut self,
        event: Event,
        window: Option<&WindowContext>,
        theme: &Theme,
    ) -> (bool, Vec<Act>) {
        if let Some(acts) = self.drag_event(&event, window, theme) {
            return (true, acts);
        }
        if let Some(acts) = self.panel_key(&event) {
            return (true, acts);
        }
        let repaint = self.host.handle_event(event, window, theme);
        (repaint, self.collect())
    }

    /// What a screen reader asks of one element of the panel.
    pub fn access_action(
        &mut self,
        id: WidgetId,
        action: Action,
        value: Option<&str>,
        window: Option<&WindowContext>,
        theme: &Theme,
    ) -> (bool, Vec<Act>) {
        let repaint = self.host.access_action(id, action, value, window, theme);
        (repaint, self.collect())
    }

    /// The presses since the last call, as acts.
    fn collect(&mut self) -> Vec<Act> {
        let acts = self
            .host
            .take_clicked()
            .into_iter()
            .filter_map(|c| self.actions.get(c.0))
            .collect::<Vec<_>>();
        // The text goes along as it is now.
        acts.into_iter()
            .map(|act| match act {
                Act::QuickTyped => typed(self.root().quick.text.text()),
                Act::ListNameTyped => Act::send(&Command::ListEditorName {
                    text: self.root().cards.name_text(),
                }),
                Act::SearchTyped => Act::send(&Command::SearchText {
                    text: self.root().find.text.text(),
                }),
                Act::QuickAdd => Act::send(&Command::Add {
                    text: self.root().quick.text.text(),
                }),
                other => other,
            })
            .collect()
    }

    pub fn cursor_at(&self, x: f32, y: f32) -> CursorKind {
        if self.dragging() {
            return if self.drag_refused() {
                CursorKind::No
            } else {
                CursorKind::Arrow
            };
        }
        self.host.cursor_at(x, y)
    }

    /// The tooltip that is due now.
    pub fn tooltip(&self) -> Option<&str> {
        self.host
            .tooltip_visible()
            .then(|| self.host.tooltip_text())
            .flatten()
    }

    /// The menu under the list button and where the button is.
    pub fn list_menu(&mut self) -> (Box<dyn Widget>, ti_ui::graphics::Rect) {
        self.actions.forget(Part::Popup);
        let menu = switcher::list_menu(&self.data.chips, &mut self.actions);
        let bounds = self.root().switcher.bounds();
        // The button is the switcher without the "+" beside it.
        let button =
            ti_ui::graphics::Rect::new(bounds.left, bounds.top, bounds.right - 38.0, bounds.bottom);
        (menu, button)
    }

    /// A context menu's widget; its entries report actions of this panel.
    pub fn menu(&mut self, entries: &[Option<acts::Entry>]) -> ti_ui::popup::MenuList {
        self.actions.forget(Part::Popup);
        let actions = &mut self.actions;
        ti_ui::popup::MenuList::new(entries.iter().map(|e| {
            e.as_ref().map(|e| {
                let id = actions.add(Part::Popup, e.act.clone());
                let entry = ti_ui::popup::MenuEntry::new(id, e.label.clone()).enabled_if(e.enabled);
                match e.name {
                    Some(name) => entry.named(name),
                    None => entry,
                }
            })
        }))
    }

    /// What a choice in a pop-up stands for.
    pub fn act_of(&self, action: ti_ui::widget::ActionId) -> Option<Act> {
        self.actions.get(action)
    }

    pub fn access(&self, out: &mut Vec<ti_ui::access::AccessNode>) {
        self.host.root().access(out);
        // Where the keyboard is, for a screen reader.
        let focused = self.host.focused();
        for node in out {
            node.focused |= focused == Some(node.id);
        }
    }
}

fn left(token: i32) -> Act {
    Act::send(&Command::LeaveDone { token })
}

fn typed(text: &str) -> Act {
    Act::send(&Command::NewTitle { text })
}

fn same_chip(a: &ti_bridge::Chip, b: &ti_bridge::Chip) -> bool {
    (a.id, &a.name, &a.color, a.count, a.selected) == (b.id, &b.name, &b.color, b.count, b.selected)
        && (a.can_move_left, a.can_move_right) == (b.can_move_left, b.can_move_right)
}
