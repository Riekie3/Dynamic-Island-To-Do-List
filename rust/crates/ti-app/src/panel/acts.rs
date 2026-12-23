//! What the panel's buttons stand for. Widgets report an [`ActionId`]; this says what to do about it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use std::borrow::Cow;

use ti_bridge::Command;
use ti_ui::controls::EditCommand;
use ti_ui::graphics::Rect;
use ti_ui::popup::Date;
use ti_ui::widget::{ActionId, WidgetId};

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// A command for the brain, as it travels.
    Send(String),
    /// Several of them, in order.
    All(Vec<String>),
    Collapse,
    Exit,
    Settings,
    /// A context menu at the pointer.
    Menu(Vec<Option<Entry>>),
    /// The list drop-down under its button.
    ListDropdown,
    /// The menu of a text box: cut, copy, paste.
    EditMenu,
    /// The add box changed, or wants its text added; [`super::PanelView`] puts the text in.
    QuickTyped,
    SearchTyped,
    ListNameTyped,
    QuickAdd,
    /// Cut, copy or paste in the add box.
    Edit(EditCommand),
    /// The due-date pop-up under this rectangle of the panel.
    Calendar(Rect, Option<Date>),
    /// A day of the calendar was pressed.
    PickDay,
    /// A row is being dragged: its priority group is wanted.
    DragRow(i64),
    /// Something started moving in the panel.
    Animate,
    /// The menu of a box in the edit form of a row.
    RowMenu(i64, WidgetId),
    RowEdit(i64, WidgetId, EditCommand),
}

impl Act {
    pub fn send(command: &Command<'_>) -> Self {
        // Writing a command of numbers and texts to a string cannot fail.
        Self::Send(serde_json::to_string(command).expect("a command is plain data"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: Cow<'static, str>,
    pub act: Act,
    pub enabled: bool,
    /// What a screen reader hears, when that is not the label.
    pub name: Option<&'static str>,
}

pub fn entry(label: &'static str, act: Act) -> Option<Entry> {
    Some(Entry {
        label: label.into(),
        act,
        enabled: true,
        name: None,
    })
}

pub fn named(label: &'static str, name: &'static str, act: Act) -> Option<Entry> {
    let mut entry = entry(label, act)?;
    entry.name = Some(name);
    Some(entry)
}

/// The parts of the panel that are built again on their own; each forgets its actions when it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Header = 1,
    Switcher,
    Popup,
    Quick,
    Rows,
    Bars,
    Card,
}

/// A handle: the list builds its rows on its own and each one registers what its buttons mean.
#[derive(Clone, Default)]
pub struct Actions(Rc<RefCell<Table>>);

#[derive(Default)]
struct Table {
    next: u32,
    acts: HashMap<u32, Act>,
}

impl Actions {
    pub fn add(&self, part: Part, act: Act) -> ActionId {
        let mut table = self.0.borrow_mut();
        table.next = (table.next + 1) & 0x00FF_FFFF;
        let id = ((part as u32) << 24) | table.next;
        table.acts.insert(id, act);
        ActionId(id)
    }

    /// Changes what a button means.
    pub fn set(&self, id: ActionId, act: Act) {
        self.0.borrow_mut().acts.insert(id.0, act);
    }

    pub fn remove(&self, id: ActionId) {
        self.0.borrow_mut().acts.remove(&id.0);
    }

    pub fn forget(&self, part: Part) {
        self.0
            .borrow_mut()
            .acts
            .retain(|id, _| id >> 24 != part as u32);
    }

    pub fn get(&self, id: ActionId) -> Option<Act> {
        self.0.borrow().acts.get(&id.0).cloned()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.0.borrow().acts.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_built_again_forgets_only_its_own() {
        let actions = Actions::default();
        let header = actions.add(Part::Header, Act::Collapse);
        let chip = actions.add(Part::Switcher, Act::send(&Command::SelectList { id: 3 }));
        assert_ne!(header, chip);
        assert_eq!(
            actions.get(chip),
            Some(Act::Send(r#"{"cmd":"select_list","id":3}"#.into()))
        );
        actions.forget(Part::Switcher);
        assert_eq!(actions.get(chip), None);
        assert_eq!(actions.get(header), Some(Act::Collapse));
        assert_eq!(actions.len(), 1);
    }
}
