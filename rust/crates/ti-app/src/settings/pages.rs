//! The six pages of `SettingsWindow.xaml`, built from the brain's `settings_page` message. Same rows, same words.

use ti_bridge::{Command, ListRow, SettingsPage};
use ti_ui::controls::ButtonStyle;
use ti_ui::theme::Theme;
use ti_ui::widget::{Align, Edges, ScrollView, Stack, StackChild, Widget};

use super::widgets::{Act, Banner, Card, Control, Data, Dot, Kind, Label, Line, Row, Tone};

pub const PAGES: [&str; 6] = [
    "General",
    "Appearance",
    "Behaviour",
    "Lists",
    "Data",
    "About",
];

/// What a page is built from, besides the brain's message.
pub struct View<'a> {
    pub page: &'a SettingsPage,
    pub data: &'a Data,
    pub theme: &'a Theme,
    /// The text of the panel's undo bar while it shows.
    pub undo: Option<&'a str>,
    /// The shortcut box has the keyboard.
    pub capturing: bool,
}

type Part = Box<dyn Widget>;

fn column(parts: Vec<Part>) -> Stack {
    let mut stack = Stack::vertical();
    for part in parts {
        stack.push(part);
    }
    stack
}

fn line_of(parts: Vec<Part>) -> Part {
    let mut stack = Stack::horizontal();
    for part in parts {
        stack.push(part);
    }
    Box::new(stack)
}

fn command(command: &Command<'_>) -> Act {
    Act::Send(serde_json::to_string(command).unwrap_or_default())
}

impl View<'_> {
    fn flag(&self, key: &str) -> bool {
        self.page
            .values
            .get(key)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    }

    fn number(&self, key: &str) -> f64 {
        self.page
            .values
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    }

    fn chosen(&self, key: &str) -> usize {
        // A pick of nothing is -1.
        self.page
            .values
            .get(key)
            .and_then(serde_json::Value::as_u64)
            .map_or(usize::MAX, |v| v as usize)
    }

    fn choices(&self, key: &str) -> &[String] {
        self.page.options.get(key).map_or(&[], Vec::as_slice)
    }

    fn label(&self, text: &str, tone: Tone) -> Label {
        Label::new(text, tone, self.theme)
    }

    fn title(&self, text: &str) -> Part {
        Box::new(
            self.label(text, Tone::PageTitle)
                .margin(0.0, 0.0, 0.0, 14.0),
        )
    }

    fn section(&self, text: &str) -> Part {
        Box::new(self.label(text, Tone::Section).margin(4.0, 16.0, 0.0, 6.0))
    }

    fn hint(&self, text: &str, tone: Tone) -> Part {
        let top = if text.is_empty() { 0.0 } else { 6.0 };
        Box::new(self.label(text, tone).margin(4.0, top, 0.0, 0.0))
    }

    fn row(&self, title: &str, description: &str, control: Part) -> Part {
        let mut words = column(vec![Box::new(self.label(title, Tone::Body))]);
        if !description.is_empty() {
            words.push(Box::new(
                self.label(description, Tone::Muted)
                    .margin(0.0, 2.0, 0.0, 0.0),
            ));
        }
        Box::new(Row::new(Box::new(words), control))
    }

    fn control(&self, id: &str, kind: Kind, name: &str) -> Control {
        Control::new(self.data, id, kind, name)
    }

    fn toggle(&self, key: &'static str, title: &str, description: &str) -> Part {
        self.toggle_if(key, title, description, true)
    }

    fn toggle_if(&self, key: &'static str, title: &str, description: &str, on: bool) -> Part {
        let kind = Kind::Toggle {
            key,
            on: self.flag(key),
        };
        let toggle = self.control(key, kind, title).enabled_if(on);
        self.row(title, description, Box::new(toggle))
    }

    fn segments(&self, key: &'static str, title: &str, description: &str) -> Part {
        let chosen = self.chosen(key);
        let parts = self
            .choices(key)
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let kind = Kind::Segment {
                    key,
                    index,
                    on: index == chosen,
                };
                let name = format!("{title}: {option}");
                Box::new(self.control(&format!("{key}.{index}"), kind, &name)) as Part
            })
            .collect();
        self.row(title, description, line_of(parts))
    }

    fn combo(&self, key: &'static str, title: &str, description: &str, enabled: bool) -> Part {
        let text = self
            .choices(key)
            .get(self.chosen(key))
            .cloned()
            .unwrap_or_default();
        let combo = self
            .control(key, Kind::Combo { key, text }, title)
            .enabled_if(enabled);
        self.row(title, description, Box::new(combo))
    }

    /// `key`, its range and steps, and how the value is written next to the slider.
    fn slider(
        &self,
        key: &'static str,
        title: &str,
        description: &str,
        range: (f64, f64, f64, f64),
        written: String,
    ) -> Part {
        let (min, max, small, large) = range;
        let kind = Kind::Slider {
            key,
            value: self.number(key),
            min,
            max,
            small,
            large,
        };
        let value = self.label(&written, Tone::Muted).width(52.0).right();
        self.row(
            title,
            description,
            line_of(vec![
                Box::new(self.control(key, kind, title)),
                Box::new(value),
            ]),
        )
    }

    fn button(&self, id: &str, label: &str, style: ButtonStyle, act: Act) -> Control {
        let kind = Kind::Push {
            label: label.to_owned(),
            style,
            act,
        };
        self.control(id, kind, label)
    }

    /// Rows in a card, a divider between each two.
    fn card(&self, rows: Vec<Part>) -> Part {
        let mut stack = Stack::vertical();
        for (i, row) in rows.into_iter().enumerate() {
            if i > 0 {
                stack.push(Box::new(Line::new()));
            }
            stack.push(row);
        }
        Box::new(Card::new(Box::new(stack), 14.0, 4.0))
    }

    /// A card with its own padding and no dividers of its own.
    fn box_of(&self, parts: Vec<Part>, pad: (f32, f32)) -> Part {
        Box::new(Card::new(Box::new(column(parts)), pad.0, pad.1))
    }

    pub fn nav(&self, chosen: usize) -> Part {
        let mut parts: Vec<Part> = vec![Box::new(
            self.label("Settings", Tone::Heading)
                .margin(12.0, 0.0, 0.0, 14.0),
        )];
        for (index, name) in PAGES.iter().enumerate() {
            let kind = Kind::Nav {
                index,
                on: index == chosen,
            };
            parts.push(Box::new(self.control(&format!("nav.{index}"), kind, name)));
        }
        Box::new(column(parts))
    }

    pub fn foot(&self) -> Part {
        let text = format!("TaskIsland {}", self.page.app_version);
        Box::new(self.label(&text, Tone::Muted).margin(12.0, 0.0, 0.0, 0.0))
    }

    pub fn page(&self, chosen: usize) -> Part {
        let parts = match chosen {
            0 => self.general(),
            1 => self.appearance(),
            2 => self.behaviour(),
            3 => self.lists(),
            4 => self.data_page(),
            _ => self.about(),
        };
        let mut stack = column(Vec::new()).with_padding(Edges {
            left: 10.0,
            top: 18.0,
            right: 12.0,
            bottom: 24.0,
        });
        for part in parts {
            stack.push(part);
        }
        Box::new(stack)
    }

    fn general(&self) -> Vec<Part> {
        vec![
            self.title("General"),
            self.card(vec![
                self.toggle(
                    "LaunchAtStartup",
                    "Start with Windows",
                    "Adds TaskIsland to Windows startup (Task Manager \u{2192} Startup apps shows it).",
                ),
                self.toggle(
                    "OpenExpanded",
                    "Open expanded when I start it",
                    "Off: it starts as the small notch. Starting with Windows always stays collapsed.",
                ),
                self.toggle("CollapseOnClickOutside", "Collapse when I click outside", ""),
                self.toggle("CollapseOnEscape", "Collapse with Esc", ""),
                self.toggle(
                    "AlwaysShowNotch",
                    "Always show the notch",
                    "Off: the notch slides up to a thin line and comes back when the mouse touches it.",
                ),
            ]),
        ]
    }

    fn appearance(&self) -> Vec<Part> {
        let notch = self.number("NotchWidth");
        let across = self.number("HorizontalOffset").round();
        let across = if across > 0.0 {
            format!("+{across} px")
        } else if across < 0.0 {
            format!("{across} px")
        } else {
            "0 px".to_owned()
        };
        vec![
            self.title("Appearance"),
            self.card(vec![
                self.segments("ThemeIndex", "Theme", "System follows the Windows app mode."),
                self.segments("AccentIndex", "Accent colour", ""),
                self.segments("DensityIndex", "Row size", ""),
                self.segments(
                    "ListSwitcherIndex",
                    "Lists at the top",
                    "Chips side by side (scroll when they do not fit), or one drop-down menu.",
                ),
            ]),
            self.section("Notch"),
            self.card(vec![
                self.slider(
                    "NotchWidth",
                    "Notch width",
                    "",
                    (160.0, 280.0, 1.0, 10.0),
                    format!("{notch:.0} px"),
                ),
                self.slider(
                    "HorizontalOffset",
                    "Horizontal position",
                    "Relative to the monitor centre. You can also drag the island anywhere on the screen.",
                    (-4000.0, 4000.0, 1.0, 100.0),
                    across,
                ),
                self.slider(
                    "TopMargin",
                    "Vertical position",
                    "Distance from the top of the monitor. 0 sticks it to the top edge; drag it anywhere to move it.",
                    (0.0, 8000.0, 1.0, 100.0),
                    format!("{:.0} px", self.number("TopMargin")),
                ),
                self.slider(
                    "PanelOpacity",
                    "Panel opacity",
                    "",
                    (0.7, 1.0, 0.01, 0.05),
                    format!("{:.0}%", self.number("PanelOpacity") * 100.0),
                ),
            ]),
            self.section("Mascot and motion"),
            self.card(vec![
                self.toggle(
                    "MascotEnabled",
                    "Show the mascot face",
                    "Off: the notch is a plain black pill with the task count.",
                ),
                self.segments("IdleIndex", "Face pops up on its own", ""),
                self.segments(
                    "CompanionIndex",
                    "Companion",
                    "Blinks, glances and breathing while the face is on screen.",
                ),
                self.toggle("AnimationsEnabled", "Animations", "Off: everything changes instantly."),
                self.toggle(
                    "FollowWindowsAnimations",
                    "Follow the Windows animation setting",
                    "When Windows has animation effects off, reduce motion here too.",
                ),
            ]),
        ]
    }

    fn behaviour(&self) -> Vec<Part> {
        let shortcut = Kind::Hotkey {
            text: self.page.toggle_hotkey.clone(),
        };
        let shortcut = self.control("hotkey", shortcut, "Open or close shortcut");
        let hint = if self.data.borrow().hint.is_empty() {
            if self.capturing {
                "Press the new shortcut (Esc to cancel)".to_owned()
            } else {
                String::new()
            }
        } else {
            self.data.borrow().hint.clone()
        };
        vec![
            self.title("Behaviour"),
            self.card(vec![
                self.combo("MonitorIndex", "Show on display", "", true),
                self.toggle("HideInFullScreen", "Hide in full-screen apps", "Videos, games and slide shows."),
                self.combo(
                    "AutoCollapseIndex",
                    "Collapse by itself",
                    "Only when the mouse is away and you are not typing.",
                    true,
                ),
                self.toggle(
                    "RestoreAfterWake",
                    "Come back after sleep or lock",
                    "Re-places the notch when the PC wakes up.",
                ),
                self.toggle("PeekOnHover", "Show the next task when I hover", ""),
                self.toggle(
                    "CompletedFadeOut",
                    "Slide out ticked tasks",
                    "Ticked tasks stay for 2 seconds, then slide away.",
                ),
                self.segments(
                    "FocusMinutesIndex",
                    "Focus session length",
                    "How long a focus timer runs when you start it on a task.",
                ),
                self.toggle(
                    "WeeklyNote",
                    "Weekly summary note",
                    "Once a week, when you open the panel, says how many tasks you finished last week.",
                ),
                self.row(
                    "Open or close shortcut",
                    "Works from any app. Click the box, then press the keys.",
                    Box::new(shortcut),
                ),
            ]),
            self.hint(&hint, Tone::Muted),
            self.hint(&self.page.hotkey_warning, Tone::Warn),
            self.section("Reminders"),
            self.card(vec![
                self.toggle(
                    "RemindersEnabled",
                    "Reminders",
                    "A notification, a pulse and a face when a task with a due date comes due.",
                ),
                self.combo(
                    "LeadIndex",
                    "Remind me before the due time",
                    "Also remind this long before. Only for tasks that have a due time, not just a date.",
                    self.page.lead_enabled,
                ),
                self.toggle(
                    "ReminderPillAlert",
                    "Widen the island when a reminder fires",
                    "Shows the task title for 5 seconds. Off: just the pulse, the face and the notification.",
                ),
                self.combo(
                    "AlertWidthIndex",
                    "Reminder width",
                    "How wide the island grows for a reminder. Compact is the small pill.",
                    self.page.alert_options_enabled,
                ),
                self.toggle_if(
                    "ReminderBlink",
                    "Blink a red border",
                    "A red light blinks around the island while the reminder shows. Steady when animations are off.",
                    self.page.alert_options_enabled,
                ),
            ]),
        ]
    }

    fn list_row(&self, row: &ListRow) -> Part {
        let id = row.id;
        let words = column(vec![
            Box::new(self.label(&row.name, Tone::Body)),
            Box::new(self.label(&row.count_text, Tone::Muted)),
        ]);
        let small = |what: &str, glyph: char, name: &str, act: Command<'_>, on: bool| {
            let kind = Kind::Glyph {
                glyph,
                act: command(&act),
            };
            Box::new(
                self.control(&format!("list.{id}.{what}"), kind, name)
                    .enabled_if(on),
            ) as Part
        };
        let mut line = Stack::horizontal();
        line.push(Box::new(Dot::new(crate::panel::colour(&row.color))));
        line.push_flex(Box::new(words), 1.0);
        line.push(small(
            "up",
            '\u{E70E}',
            "Move up",
            Command::ListUp { id },
            row.can_up,
        ));
        line.push(small(
            "down",
            '\u{E70D}',
            "Move down",
            Command::ListDown { id },
            row.can_down,
        ));
        line.push(small(
            "edit",
            '\u{E70F}',
            "Rename or change colour",
            Command::EditList { id },
            true,
        ));
        line.push(small(
            "delete",
            '\u{E74D}',
            "Delete",
            Command::DeleteList { id },
            row.can_delete,
        ));
        let mut padded = Stack::vertical();
        padded.push_child(StackChild::fixed(Box::new(line)).with_margin(Edges {
            left: 0.0,
            top: 4.0,
            right: 0.0,
            bottom: 4.0,
        }));
        Box::new(padded)
    }

    /// A button on its own line, at the left.
    fn left(&self, button: Control, top: f32) -> Part {
        let mut line = Stack::horizontal();
        line.push_child(StackChild::fixed(Box::new(button)).with_margin(Edges {
            left: 0.0,
            top,
            right: 0.0,
            bottom: 0.0,
        }));
        Box::new(line)
    }

    fn lists(&self) -> Vec<Part> {
        let rows = self
            .page
            .list_rows
            .iter()
            .map(|r| self.list_row(r))
            .collect();
        let new = self
            .button(
                "new_list",
                "New list\u{2026}",
                ButtonStyle::Text,
                command(&Command::NewList),
            )
            .enabled_if(self.page.can_add_list);
        vec![
            self.title("Lists"),
            self.box_of(rows, (8.0, 6.0)),
            self.left(new, 10.0),
            self.hint(&self.page.lists_message, Tone::Warn),
            self.section("Where new tasks go"),
            self.card(vec![
                self.combo(
                    "DefaultListIndex",
                    "Default list",
                    "Where quick-add puts a task when All lists is showing.",
                    true,
                ),
                self.segments(
                    "PillScopeIndex",
                    "The notch counts",
                    "Which tasks the number on the notch adds up.",
                ),
            ]),
        ]
    }

    /// A row with one button.
    fn action(
        &self,
        title: &str,
        description: &str,
        label: &str,
        style: ButtonStyle,
        act: Command<'_>,
        enabled: bool,
    ) -> Part {
        let button = self
            .button(label, label, style, command(&act))
            .enabled_if(enabled);
        self.row(title, description, Box::new(button))
    }

    fn data_page(&self) -> Vec<Part> {
        let free = !self.page.busy;
        let plain = ButtonStyle::Text;
        let danger = ButtonStyle::DangerText;
        let mut parts = vec![
            self.title("Data"),
            self.card(vec![self.toggle(
                "DailyBackupEnabled",
                "Back up every day",
                &self.page.last_backup,
            )]),
            self.section("Move your tasks"),
            self.card(vec![
                self.action(
                    "Export to a file",
                    "Saves your lists and tasks as a JSON file.",
                    "Export JSON\u{2026}",
                    plain,
                    Command::Export,
                    free,
                ),
                self.action(
                    "Import from a file",
                    "Merge into what you have, or replace everything.",
                    "Import JSON\u{2026}",
                    plain,
                    Command::Import,
                    free,
                ),
            ]),
            self.section("Backups"),
            self.card(vec![
                self.action(
                    "Back up now",
                    "Saves a copy of everything wherever you choose.",
                    "Back up now\u{2026}",
                    plain,
                    Command::BackupNow,
                    free,
                ),
                self.action(
                    "Restore from a backup",
                    "Replaces your data with a backup. Your current data is saved first.",
                    "Restore\u{2026}",
                    plain,
                    Command::Restore,
                    free,
                ),
                self.action(
                    "Open the data folder",
                    &self.page.data_folder,
                    "Open folder",
                    plain,
                    Command::OpenDataFolder,
                    free,
                ),
                self.action(
                    "Delete all backups",
                    "Removes every file in the Backups folder. Your tasks and settings are kept.",
                    "Delete all\u{2026}",
                    danger,
                    Command::DeleteAllBackups,
                    free,
                ),
            ]),
            self.section("Tidy up"),
            self.card(vec![self.action(
                "Clear completed tasks",
                "Removes every ticked task in all lists. You can undo for 5 seconds.",
                "Clear completed\u{2026}",
                plain,
                Command::ClearAllCompleted,
                true,
            )]),
            self.section("Reset"),
            self.card(vec![self.action(
                "Reset TaskIsland",
                "Deletes all lists, tasks, settings and backups, and returns the app to its first-run state.",
                "Reset everything\u{2026}",
                danger,
                Command::Reset,
                true,
            )]),
            self.hint(
                &self.page.data_status,
                if self.page.data_status_error {
                    Tone::Warn
                } else {
                    Tone::Muted
                },
            ),
        ];
        if let Some(text) = self.undo {
            let undo = self.button(
                "undo",
                "Undo",
                ButtonStyle::PrimaryText,
                command(&Command::Undo),
            );
            let mut line = Stack::horizontal();
            line.push_flex(Box::new(self.label(text, Tone::Plain)), 1.0);
            line.push(Box::new(undo));
            let mut holder = Stack::vertical();
            holder.push_child(
                StackChild::fixed(Box::new(Banner::new(Box::new(line)))).with_margin(Edges {
                    left: 0.0,
                    top: 8.0,
                    right: 0.0,
                    bottom: 0.0,
                }),
            );
            parts.push(Box::new(holder));
        }
        parts
    }

    fn fact(&self, name: &str, value: &str) -> Part {
        let mut line = Stack::horizontal().with_cross_align(Align::Start);
        line.push(Box::new(
            self.label(name, Tone::Muted)
                .width(110.0)
                .margin(0.0, 3.0, 0.0, 3.0),
        ));
        line.push_flex(
            Box::new(self.label(value, Tone::Plain).margin(0.0, 3.0, 0.0, 3.0)),
            1.0,
        );
        Box::new(line)
    }

    fn link(&self, label: &str, url: &str) -> Part {
        let act = command(&Command::OpenLink { url });
        Box::new(self.button(label, label, ButtonStyle::Text, act))
    }

    fn spaced(parts: Vec<Part>, gap: f32, top: f32) -> Part {
        let mut line = Stack::horizontal().with_spacing(gap).with_padding(Edges {
            left: 0.0,
            top,
            right: 0.0,
            bottom: 0.0,
        });
        for part in parts {
            line.push(part);
        }
        Box::new(line)
    }

    fn about(&self) -> Vec<Part> {
        let page = self.page;
        let program = self.box_of(
            vec![
                Box::new(self.label("TaskIsland", Tone::Name)),
                Box::new(
                    self.label("A Dynamic Island style to-do list for Windows 11.", Tone::Muted)
                        .margin(0.0, 2.0, 0.0, 12.0),
                ),
                self.fact("Version", &page.app_version),
                self.fact("Built", &page.build_date),
                self.fact("Runtime", &page.runtime),
                self.fact("Data folder", &page.data_folder),
                Box::new(
                    self.label(
                        "Your tasks never leave this PC. If you allow it, TaskIsland asks GitHub once a day whether a \
                         new version exists; nothing about you is sent.",
                        Tone::Plain,
                    )
                    .margin(0.0, 12.0, 0.0, 0.0),
                ),
            ],
            (16.0, 14.0),
        );

        let check = self
            .button(
                "check_updates",
                "Check for updates",
                ButtonStyle::Text,
                command(&Command::CheckUpdates),
            )
            .enabled_if(!page.checking_update);
        let mut status = Stack::horizontal().with_padding(Edges {
            left: 0.0,
            top: 10.0,
            right: 0.0,
            bottom: 0.0,
        });
        status.push(Box::new(check));
        status.push_flex(
            Box::new(
                self.label(&page.update_status, Tone::Plain)
                    .margin(12.0, 0.0, 0.0, 0.0),
            ),
            1.0,
        );
        let mut updates: Vec<Part> = vec![
            self.toggle(
                "UpdateCheckEnabled",
                "Check once a day",
                "Asks GitHub whether a new version exists. Nothing is downloaded or installed by itself.",
            ),
            Box::new(Line::new()),
            Box::new(status),
        ];
        if page.has_update_notes {
            let notes = self.label(&page.update_notes, Tone::Muted);
            let mut holder = Stack::vertical().with_padding(Edges {
                left: 0.0,
                top: 10.0,
                right: 0.0,
                bottom: 0.0,
            });
            holder.push(Box::new(
                ScrollView::new(Box::new(notes)).with_max_height(140.0),
            ));
            updates.push(Box::new(holder));
        }
        if page.can_open_update_page {
            let open = self.button(
                "open_update_page",
                "Open download page",
                ButtonStyle::Text,
                command(&Command::OpenUpdatePage),
            );
            let skip = self
                .button(
                    "skip_update",
                    "Skip this version",
                    ButtonStyle::Text,
                    command(&Command::SkipUpdate),
                )
                .enabled_if(page.can_skip_update);
            updates.push(Self::spaced(
                vec![Box::new(open), Box::new(skip)],
                8.0,
                10.0,
            ));
        }
        updates.push(Box::new(
            self.label(
                "To update, run the new installer over the old one (portable: unzip the new version). Nothing opens \
                 until you click.",
                Tone::Muted,
            )
            .margin(0.0, 8.0, 0.0, 0.0),
        ));

        let credits = vec![
            Box::new(self.label("Developed by RieSources", Tone::Body)) as Part,
            Box::new(
                self.label("rie-sources.com", Tone::Muted)
                    .margin(0.0, 2.0, 0.0, 10.0),
            ),
            Self::spaced(
                vec![
                    self.link("Open rie-sources.com", "https://rie-sources.com"),
                    self.link(
                        "Open GitHub page",
                        "https://github.com/Riekie3/Dynamic-Island-To-Do-List",
                    ),
                ],
                8.0,
                0.0,
            ),
            Box::new(
                self.label(
                    "The buttons open your browser. Nothing opens until you click.",
                    Tone::Muted,
                )
                .margin(0.0, 8.0, 0.0, 0.0),
            ),
        ];

        vec![
            self.title("About"),
            program,
            self.section("Updates"),
            self.box_of(updates, (16.0, 12.0)),
            self.section("Credits"),
            self.box_of(credits, (16.0, 12.0)),
        ]
    }
}
