//! The tray icon (`TrayIconService.cs`): always there while the program runs, so that it can always be seen and ended.
//! A click toggles the panel, a double-click opens it, a right-click shows the menu; reminders use its notification.

use std::time::Duration;

use ti_bridge::Command;
use ti_win::desktop;
use ti_win::tray::{BALLOON_CLICKED, MenuLine, TrayIcon, tray_icon_size_px};
use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP};

use super::App;
use crate::tray_art;

const OPEN: u32 = 1;
const EXPAND: u32 = 2;
const SHOW: u32 = 3;
const PAUSE: u32 = 4;
const UPDATE: u32 = 5;
const SETTINGS: u32 = 6;
const EXIT: u32 = 7;
const COLLAPSE: u32 = 8;

/// The name shown with the pointer on the icon. "(Rust)" marks the rebuild until it takes over the real name.
const NAME: &str = if cfg!(feature = "final-identity") {
    "TaskIsland"
} else {
    "TaskIsland (Rust)"
};

#[derive(Default)]
pub struct Tray {
    icon: Option<TrayIcon>,
    /// What the picture was drawn for: light taskbar, paused.
    look: (bool, bool),
    /// The count of the pill, and whether all is done.
    pub count: String,
    pub all_done: bool,
    /// The version an update is offered for.
    pub update: Option<String>,
    /// The button-up after a double-click is not a second click.
    swallow_up: bool,
}

impl App {
    fn tray_tip(&self) -> String {
        if self.living.paused {
            format!("{NAME} \u{2014} Paused")
        } else if self.tray.all_done {
            format!("{NAME} \u{2014} all done")
        } else {
            format!("{NAME} \u{2014} {} left", self.tray.count)
        }
    }

    /// The icon follows the taskbar and is dimmed while paused; its text follows the count.
    pub(super) fn update_tray(&mut self) {
        let look = (desktop::taskbar_is_light(), self.living.paused);
        let tip = self.tray_tip();
        let redraw = std::mem::replace(&mut self.tray.look, look) != look;
        let Some(icon) = self.tray.icon.as_mut() else {
            return;
        };
        if redraw {
            let size = tray_icon_size_px();
            icon.set_image(&tray_art::render(size, look.0, look.1), size);
        }
        icon.set_tip(&tip);
    }

    /// Puts the icon in the tray; `force` adds it again, after Explorer has started again.
    pub(super) fn show_tray(&mut self, force: bool) {
        if self.exiting {
            return;
        }
        if let Some(icon) = self.tray.icon.as_mut() {
            if force {
                icon.recreate();
                self.log("tray icon added again");
            } else if !icon.added() {
                // The taskbar was not there yet (early at sign-in, or just after a wake).
                icon.recreate();
            }
            self.update_tray();
            return;
        }
        let look = (desktop::taskbar_is_light(), self.living.paused);
        let size = tray_icon_size_px();
        let pixels = tray_art::render(size, look.0, look.1);
        match TrayIcon::new(self.main, 1, &pixels, size, &self.tray_tip()) {
            Ok(icon) => {
                self.log(if icon.added() {
                    "tray icon shown"
                } else {
                    "the tray icon could not be added"
                });
                self.tray.look = look;
                self.tray.icon = Some(icon);
            }
            Err(error) => self.log(&format!("the tray icon could not be made: {error}")),
        }
    }

    pub(super) fn remove_tray(&mut self) {
        self.tray.icon = None;
    }

    pub(super) fn balloon(&mut self, title: &str, text: &str) {
        self.log(&format!("balloon: {title} / {text}"));
        if let Some(icon) = self.tray.icon.as_ref() {
            icon.balloon(title, text);
        }
    }

    /// What the mouse did to the icon. True: the menu is wanted.
    pub(super) fn tray_mouse(&mut self, message: u32) -> bool {
        match message {
            WM_LBUTTONUP => {
                if !std::mem::take(&mut self.tray.swallow_up) {
                    self.toggle_from_tray();
                }
            }
            WM_LBUTTONDBLCLK => {
                self.tray.swallow_up = true;
                self.open_from_outside();
            }
            WM_RBUTTONUP => return true,
            BALLOON_CLICKED => {
                self.log("balloon clicked");
                self.send(&Command::NotifyClicked);
            }
            _ => {}
        }
        false
    }

    /// A click on the icon while the panel is open first takes the focus away, which already closed it (click outside),
    /// so that click must not open it again.
    fn toggle_from_tray(&mut self) {
        if self.expanded {
            self.collapse();
            return;
        }
        let just = self
            .living
            .closed_outside
            .is_some_and(|at| at.elapsed() < Duration::from_millis(500));
        if !just {
            self.open_from_outside();
        }
    }

    pub(super) fn tray_menu(&self) -> Vec<MenuLine> {
        let item = |id, text: &str| MenuLine::Item {
            id,
            text: text.into(),
            enabled: true,
            default: id == OPEN,
        };
        let l = &self.living;
        let mut lines = vec![
            item(OPEN, "Open TaskIsland"),
            // The line does what it says, although opening the menu may have closed the panel (click outside).
            if self.expanded {
                item(COLLAPSE, "Collapse")
            } else {
                item(EXPAND, "Expand")
            },
            MenuLine::Item {
                id: SHOW,
                text: if l.user_hidden { "Show" } else { "Hide" }.into(),
                enabled: !l.paused,
                default: false,
            },
            item(
                PAUSE,
                if l.paused {
                    "Resume visibility"
                } else {
                    "Pause visibility"
                },
            ),
            MenuLine::Separator,
        ];
        if let Some(version) = &self.tray.update {
            lines.push(item(
                UPDATE,
                &format!("Update available ({version})\u{2026}"),
            ));
        }
        lines.push(item(SETTINGS, "Settings\u{2026}"));
        lines.push(item(EXIT, "Exit"));
        lines
    }

    pub(super) fn tray_chosen(&mut self, id: u32) {
        match id {
            OPEN => self.open_from_outside(),
            COLLAPSE => self.collapse(),
            EXPAND => self.open_from_outside(),
            SHOW => self.set_user_hidden(!self.living.user_hidden),
            PAUSE => self.set_paused(!self.living.paused),
            // The window itself comes with phase 7.
            SETTINGS | UPDATE => self.send(&Command::SettingsOpen),
            EXIT => self.exit(0),
            _ => {}
        }
    }

    /// Tray Hide and Show: automatic events (wake, the end of a full-screen program) may show it again.
    fn set_user_hidden(&mut self, hidden: bool) {
        self.living.user_hidden = hidden;
        self.log(if hidden {
            "notch hidden by the user"
        } else {
            "notch shown by the user"
        });
        if hidden && self.expanded {
            self.collapse();
        }
        self.apply_visibility();
        self.update_tray();
    }

    /// Tray Pause: hidden, and nothing automatic shows it until Resume.
    fn set_paused(&mut self, paused: bool) {
        self.living.paused = paused;
        if !paused {
            self.living.user_hidden = false;
        }
        self.log(if paused {
            "visibility paused"
        } else {
            "visibility resumed"
        });
        if paused && self.expanded {
            self.collapse();
        }
        self.apply_visibility();
        self.update_tray();
    }

    /// The only way the program ends: the icon goes at once, then the windows, then the brain saves and lets go.
    pub(super) fn exit(&mut self, code: i32) {
        if std::mem::replace(&mut self.exiting, true) {
            return;
        }
        self.log("exit requested");
        self.popups.close();
        self.remove_tray();
        self.window.hide();
        self.exit_code = code;
        self.then(|app| ti_win::message_window::quit(app.exit_code));
    }
}
