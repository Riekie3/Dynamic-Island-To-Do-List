//! What the panel's buttons stand for. Widgets report an [`ActionId`]; this says what to do about it.

use std::collections::HashMap;

use std::borrow::Cow;

use ti_bridge::Command;
use ti_ui::controls::EditCommand;
use ti_ui::widget::ActionId;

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
    QuickAdd,
    /// Cut, copy or paste in the add box.
    Edit(EditCommand),
}

impl Act {
    pub fn send(command: &Command<'_>) -> Self {
        Self::Send(serde_json::to_string(command).expect("a command is plain data"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: Cow<'static, str>,
    pub act: Act,
    pub enabled: bool,
}

pub fn entry(label: &'static str, act: Act) -> Option<Entry> {
    Some(Entry {
        label: label.into(),
        act,
        enabled: true,
    })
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

#[derive(Default)]
pub struct Actions {
    next: u32,
    acts: HashMap<u32, Act>,
}

impl Actions {
    pub fn add(&mut self, part: Part, act: Act) -> ActionId {
        self.next = (self.next + 1) & 0x00FF_FFFF;
        let id = ((part as u32) << 24) | self.next;
        self.acts.insert(id, act);
        ActionId(id)
    }

    pub fn forget(&mut self, part: Part) {
        self.acts.retain(|id, _| id >> 24 != part as u32);
    }

    pub fn get(&self, id: ActionId) -> Option<&Act> {
        self.acts.get(&id.0)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.acts.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_built_again_forgets_only_its_own() {
        let mut actions = Actions::default();
        let header = actions.add(Part::Header, Act::Collapse);
        let chip = actions.add(Part::Switcher, Act::send(&Command::SelectList { id: 3 }));
        assert_ne!(header, chip);
        assert_eq!(
            actions.get(chip),
            Some(&Act::Send(r#"{"cmd":"select_list","id":3}"#.into()))
        );
        actions.forget(Part::Switcher);
        assert_eq!(actions.get(chip), None);
        assert_eq!(actions.get(header), Some(&Act::Collapse));
        assert_eq!(actions.len(), 1);
    }
}
