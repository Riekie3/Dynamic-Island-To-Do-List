//! The messages, as they travel between the two halves (JSON, `snake_case`).

use serde::{Deserialize, Serialize};

/// Something the user or a window did. Results arrive as events.
#[derive(Serialize, Debug)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command<'a> {
    Add {
        text: &'a str,
    },
    Tick {
        id: i64,
        on: bool,
    },
    Delete {
        id: i64,
    },
    Undo,
    /// A row has finished its leaving animation.
    LeaveDone {
        token: i32,
    },
    Export,
    NewList,
    /// A button on the reminder pill, by its position.
    AlertAction {
        index: i32,
    },
    /// The tray balloon was clicked.
    NotifyClicked,
    /// Writes a warning into the brain's log file, the only log.
    Log {
        text: &'a str,
    },
    /// Scenario only (test builds of the brain).
    TestWake {
        count: i32,
    },
}

/// A question with an answer that needs no waiting and changes nothing.
#[derive(Serialize, Debug)]
#[serde(tag = "q", rename_all = "snake_case")]
pub enum Question<'a> {
    Version,
    /// What is wrong with this list name, while the list dialog is open.
    ListName {
        name: &'a str,
    },
}

/// Something the brain says. Read after the call into the brain has returned.
#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Ready,
    StartFailed {
        text: String,
    },
    Error {
        text: String,
    },
    Panel(Box<Panel>),
    RowLeave {
        id: i64,
        kind: String,
        token: i32,
    },
    Face {
        name: String,
    },
    Appearance {
        light: bool,
    },
    /// Open the panel (a second start, a clicked balloon, a start without `--startup`).
    Open,
    /// The logic ends the program.
    Exit {
        code: i32,
    },
    /// The settings window is wanted, on this page.
    OpenSettings {
        page: String,
    },
    /// A tray balloon.
    Notify {
        title: String,
        text: String,
    },
    OpenFolder {
        path: String,
    },
    Window {
        #[serde(rename = "do")]
        action: String,
    },
    Tray {
        force: bool,
    },
    Woke {
        count: i32,
    },
}

/// The panel as it should look now.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct Panel {
    pub pill: String,
    pub footer: String,
    pub notice: String,
    pub rows: Vec<Row>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Row {
    pub id: i64,
    pub title: String,
    pub due: String,
    pub done: bool,
    pub overdue: bool,
    pub priority: String,
}

/// A question the brain needs answered before it can go on (a dialog).
#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Ask {
    SaveFile(FileRequest),
    OpenFile(FileRequest),
    Confirm {
        title: String,
        message: String,
        button: String,
        danger: bool,
    },
    Info {
        title: String,
        message: String,
    },
    Choose {
        title: String,
        message: String,
        buttons: Vec<Choice>,
    },
    EditList {
        title: String,
        button: String,
        name: String,
        color: String,
    },
    DeleteList {
        name: String,
        count: i32,
        lists: Vec<ListRef>,
    },
    /// The database cannot be opened at start-up.
    StartFailure {
        details: String,
    },
    /// What came of a restore at start-up.
    StartInfo {
        heading: String,
        text: String,
        error: bool,
    },
    /// Show this reminder as a pill? Answer from the window state at once, without a message loop.
    Alert {
        title: String,
        text: String,
        list: Option<i64>,
        early: bool,
        buttons: Vec<PillButton>,
    },
}

#[derive(Deserialize, Debug, Clone)]
pub struct PillButton {
    pub text: String,
    /// Its name for screen readers.
    pub name: String,
    pub primary: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct FileRequest {
    pub title: String,
    pub filter: String,
    pub name: String,
    pub folder: String,
    pub ext: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Choice {
    pub text: String,
    pub kind: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct ListRef {
    pub id: i64,
    pub name: String,
}

/// The answer to an [`Ask`].
#[derive(Serialize, Debug, Clone)]
#[serde(untagged)]
pub enum Answer {
    /// A file dialog: the chosen path, or none when cancelled.
    File {
        path: Option<String>,
    },
    /// Confirm and info dialogs.
    Ok {
        ok: bool,
    },
    /// The index of the clicked button, or -1.
    Choice {
        index: i32,
    },
    List {
        ok: bool,
        name: String,
        color: String,
    },
    DeleteList {
        ok: bool,
        move_to: Option<i64>,
    },
    /// `open_folder`, `restore` or `exit`.
    Startup {
        choice: String,
    },
    Alert {
        shown: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_and_questions_travel_in_snake_case() {
        let text = serde_json::to_string(&Command::LeaveDone { token: 3 }).unwrap();
        assert_eq!(text, r#"{"cmd":"leave_done","token":3}"#);
        let text = serde_json::to_string(&Question::ListName { name: "A" }).unwrap();
        assert_eq!(text, r#"{"q":"list_name","name":"A"}"#);
    }

    #[test]
    fn an_unknown_event_is_an_error_not_a_panic() {
        assert!(serde_json::from_str::<Event>(r#"{"ev":"nonsense"}"#).is_err());
        assert!(serde_json::from_str::<Event>("not json").is_err());
        let Ok(Event::Window { action }) =
            serde_json::from_str(r#"{"ev":"window","do":"collapse"}"#)
        else {
            panic!("window event");
        };
        assert_eq!(action, "collapse");
    }
}
