//! The keys that act on the whole panel, before any control sees them (`HandlePanelKey`).

use ti_bridge::Command;
use ti_ui::widget::Event;
use ti_ui::window::Modifiers;

use super::PanelView;
use super::acts::Act;

const VK_TAB: u32 = 0x09;
const VK_ESCAPE: u32 = 0x1B;
const VK_D: u32 = 0x44;
const VK_F: u32 = 0x46;

/// The digit of a number key, from either row.
fn digit(vk: u32) -> Option<i32> {
    match vk {
        0x30..=0x39 => Some((vk - 0x30) as i32),
        0x60..=0x69 => Some((vk - 0x60) as i32),
        _ => None,
    }
}

/// What Ctrl with this key asks for.
fn shortcut(vk: u32, modifiers: Modifiers) -> Option<Act> {
    let Modifiers { ctrl, shift, alt } = modifiers;
    if !ctrl || alt || (shift && vk != VK_TAB) {
        return None;
    }
    let command = match vk {
        VK_F => Command::StartSearch,
        VK_D => Command::SelectToday,
        VK_TAB => Command::SelectNextChip {
            step: if shift { -1 } else { 1 },
        },
        _ => Command::SelectChip { digit: digit(vk)? },
    };
    Some(Act::send(&command))
}

impl PanelView {
    pub fn set_collapse_on_escape(&mut self, on: bool) {
        self.collapse_on_escape = on;
    }

    /// Esc closes the innermost thing: a card or the open form, the search, the typed text, then the panel.
    /// Menus and the calendar are windows of their own and take their Esc before it gets here.
    fn escape(&mut self) -> Vec<Act> {
        if self.data.card.is_some() || self.data.rows.iter().any(|r| r.edit.is_some()) {
            return vec![Act::send(&Command::CancelTransient)];
        }
        if self.data.search.on {
            return vec![Act::send(&Command::EndSearch)];
        }
        let focused = self.host.focused().is_some();
        let typed = &mut self.root().quick.text;
        if focused && !typed.text().is_empty() {
            typed.set_text(String::new());
            return vec![Act::send(&Command::NewTitle { text: "" })];
        }
        vec![Act::Collapse]
    }

    /// `Some` when the key was the panel's.
    pub(super) fn panel_key(&mut self, event: &Event) -> Option<Vec<Act>> {
        let Event::KeyDown { vk, modifiers } = *event else {
            return None;
        };
        if vk == VK_ESCAPE && self.collapse_on_escape {
            return Some(self.escape());
        }
        if self.root().cards.open() {
            return None;
        }
        shortcut(vk, modifiers).map(|act| vec![act])
    }
}

#[cfg(test)]
mod tests {
    use ti_bridge::{Panel, Search};
    use ti_ui::theme::Theme;

    use super::*;

    fn press(view: &mut PanelView, vk: u32, ctrl: bool, shift: bool) -> Vec<Act> {
        let modifiers = Modifiers {
            ctrl,
            shift,
            alt: false,
        };
        let event = Event::KeyDown { vk, modifiers };
        view.event(event, None, &Theme::dark()).1
    }

    #[test]
    fn ctrl_keys_choose_the_list() {
        let mut view = PanelView::new();
        let select = |digit| vec![Act::send(&Command::SelectChip { digit })];
        assert_eq!(press(&mut view, 0x31, true, false), select(1));
        assert_eq!(press(&mut view, 0x60, true, false), select(0));
        assert_eq!(
            press(&mut view, VK_TAB, true, true),
            vec![Act::send(&Command::SelectNextChip { step: -1 })]
        );
        assert_eq!(
            press(&mut view, VK_F, true, false),
            vec![Act::send(&Command::StartSearch)]
        );
        assert!(press(&mut view, VK_D, true, true).is_empty());
    }

    #[test]
    fn escape_ends_the_search_before_it_closes_the_panel() {
        let mut view = PanelView::new();
        let searching = Panel {
            search: Search {
                on: true,
                ..Search::default()
            },
            ..Panel::default()
        };
        view.update(searching, &Theme::dark());
        assert_eq!(
            press(&mut view, VK_ESCAPE, false, false),
            vec![Act::send(&Command::EndSearch)]
        );
        view.update(Panel::default(), &Theme::dark());
        assert_eq!(
            press(&mut view, VK_ESCAPE, false, false),
            vec![Act::Collapse]
        );
    }
}
