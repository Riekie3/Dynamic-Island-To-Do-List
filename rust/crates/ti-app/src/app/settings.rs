//! The program's side of the Settings window: opening and closing it, and what is done with what the user does there.

use ti_bridge::{Command, SettingsPage};
use ti_ui::popup::{Kind, MenuEntry, MenuList, PopupEvent, Popups, Side, Spec, Surface};
use ti_ui::widget::{ActionId, ScrollView, Widget};
use ti_win::desktop;

use super::App;
use crate::dialogs;
use crate::settings::{
    Act, NEWS_ACTS, NEWS_CHAR, NEWS_CLOSE, NEWS_KEY, NEWS_POPUP, NEWS_TIP, SettingsWindow,
};

/// The open window with its drop-downs.
pub(super) struct Open {
    pub window: SettingsWindow,
    popups: Popups,
    /// The row whose drop-down is open.
    combo: Option<&'static str>,
}

impl App {
    /// `SettingsLauncher.Show`: one window; asked for again, it comes to the front.
    pub(super) fn open_settings(&mut self, page: &str) {
        if let Some(open) = &self.settings {
            if !page.is_empty() {
                open.window.select(page);
            }
            open.window.front();
            return;
        }
        let theme = self.scene.borrow().theme;
        match SettingsWindow::new(self.main, theme, page) {
            Ok(window) => {
                window.set_undo(self.undo.as_deref());
                dialogs::set_context(window.hwnd().0 as isize, theme);
                let popups = Popups::new(window.hwnd());
                self.settings = Some(Open {
                    window,
                    popups,
                    combo: None,
                });
                self.send(&Command::Log {
                    text: "settings window opened (backdrop: solid)",
                });
                self.send(&Command::SettingsOpen);
            }
            Err(error) => self.log(&format!("could not open the settings window: {error}")),
        }
    }

    /// The window the dialogs belong to; 0 while it is closed.
    pub(super) fn settings_owner(&self) -> isize {
        self.settings
            .as_ref()
            .map_or(0, |open| open.window.hwnd().0 as isize)
    }

    pub(super) fn settings_page(&mut self, page: SettingsPage) {
        if let Some(open) = &mut self.settings {
            open.window.set_page(page);
        }
    }

    fn close_settings(&mut self) {
        if self.settings.take().is_some() {
            let theme = self.scene.borrow().theme;
            dialogs::set_context(0, theme);
            // The brain saves a slider's last value and lets go of the page's logic.
            self.send(&Command::SettingsClose);
            self.send(&Command::Log {
                text: "settings window closed",
            });
        }
    }

    pub(super) fn settings_news(&mut self, news: usize, value: isize) {
        match news {
            NEWS_CLOSE => self.close_settings(),
            NEWS_ACTS => self.settings_acts(),
            NEWS_POPUP => self.settings_popup(),
            NEWS_KEY | NEWS_CHAR => {
                if let Some(open) = &mut self.settings {
                    if news == NEWS_KEY {
                        open.popups.key(value as u32);
                    } else if let Some(c) = char::from_u32(value as u32) {
                        open.popups.char(c);
                    }
                }
            }
            NEWS_TIP => {
                let theme = self.scene.borrow().theme;
                if let Some(open) = &mut self.settings {
                    match open.window.tooltip() {
                        Some(text) => {
                            let (x, y) = desktop::pointer();
                            let _ = open.popups.tooltip(&text, x, y, &theme);
                        }
                        None => open.popups.hide_tooltip(),
                    }
                }
            }
            _ => {}
        }
    }

    fn settings_acts(&mut self) {
        let Some(open) = &self.settings else {
            return;
        };
        for act in open.window.take_acts() {
            match act {
                Act::Send(command) => self.send_text(command),
                Act::Set(key, value) => self.send(&Command::Set { key, value }),
                Act::Nav(index) => {
                    if let Some(open) = &self.settings {
                        open.window.navigate(index);
                    }
                }
                Act::Combo(key, place) => self.open_combo(key, place),
                Act::Rebind(text) => {
                    self.send(&Command::RebindHotkey { text: &text });
                    self.then(|a| {
                        if let Some(open) = &a.settings {
                            open.window.shortcut_answered();
                        }
                    });
                }
                // Only the dialogs make these.
                Act::Press(_) | Act::Pick(_) | Act::Choose(_) => {}
                Act::Unfocus => {
                    if let Some(open) = &self.settings {
                        open.window.unfocus();
                    }
                }
            }
        }
        if let Some(open) = &self.settings {
            open.window.update_access();
        }
    }

    fn open_combo(&mut self, key: &'static str, place: ti_ui::graphics::Rect) {
        let theme = self.scene.borrow().theme;
        let Some(open) = &mut self.settings else {
            return;
        };
        let (options, chosen) = open.window.choices(key);
        let entries = options.iter().enumerate().map(|(i, option)| {
            let action = ActionId(i as u32);
            Some(MenuEntry::new(action, option.as_str()).current_if(i == chosen))
        });
        let menu: Box<dyn Widget> = Box::new(MenuList::new(entries));
        // `MaxHeight="260"`.
        let content = Box::new(ScrollView::new(menu).with_max_height(256.0));
        let anchor = open.window.on_screen(place);
        let spec = Spec {
            content,
            anchor,
            side: Side::Below {
                gap: (anchor.height / 8).max(4),
            },
            surface: Surface::MENU,
            kind: Kind::Menu,
            width: Some(place.width()),
        };
        match open.popups.open(spec, &theme) {
            Ok(_) => {
                open.combo = Some(key);
                open.window.set_popup_open(true);
            }
            Err(error) => self.log(&format!("a list could not be opened: {error}")),
        }
    }

    fn settings_popup(&mut self) {
        let Some(open) = &mut self.settings else {
            return;
        };
        let mut chosen = None;
        for event in open.popups.events() {
            if let PopupEvent::Clicked(action) = event {
                chosen = open.combo.map(|key| (key, action.0));
            }
        }
        if !open.popups.is_open() {
            open.popups.close();
            open.window.set_popup_open(false);
        }
        if let Some((key, index)) = chosen {
            self.send(&Command::Set {
                key,
                value: index.into(),
            });
        }
    }
}
