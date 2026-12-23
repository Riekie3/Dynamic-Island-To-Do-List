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
    // One command for each thing a view can do (brain/Brain.Commands.cs).
    IgnoreTypedDate,
    CyclePriority,
    SelectToday,
    StartSearch,
    EndSearch,
    CancelEdit,
    SaveEdit,
    ClearDue,
    CardNewList,
    SaveListEditor,
    ChooseMove,
    ChooseDelete,
    ConfirmDeleteList,
    CancelOverlay,
    ConfirmYes,
    ConfirmNo,
    ClearCompleted,
    OpenWeek,
    WeekEarlier,
    WeekLater,
    CloseWeek,
    DismissNotice,
    NoticeAction,
    DismissReminder,
    ReminderDone,
    CancelTransient,
    PanelOpened,
    NewTitle {
        text: &'a str,
    },
    SetPriority {
        priority: &'a str,
    },
    QuickAddList {
        id: i64,
    },
    SelectList {
        id: i64,
    },
    SelectChip {
        digit: i32,
    },
    SelectNextChip {
        step: i32,
    },
    SetFilter {
        filter: &'a str,
    },
    SearchText {
        text: &'a str,
    },
    MoveTask {
        id: i64,
        slot: i32,
    },
    StepTask {
        id: i64,
        direction: i32,
    },
    SetStepsExpanded {
        id: i64,
        on: bool,
    },
    ToggleSteps {
        id: i64,
    },
    TickStep {
        id: i64,
        step: i64,
        on: bool,
    },
    StartFocus {
        id: i64,
    },
    FocusPause,
    FocusResume,
    FocusAdd {
        minutes: i32,
    },
    FocusStop,
    SaveAndFocus {
        id: i64,
    },
    BeginEdit {
        id: i64,
    },
    EditText {
        field: &'a str,
        text: &'a str,
    },
    SetEditPriority {
        priority: &'a str,
    },
    SetEditList {
        list: i64,
    },
    SetEditDate {
        date: Option<&'a str>,
    },
    SetEditRepeat {
        index: i32,
    },
    StepText {
        index: i32,
        text: &'a str,
    },
    StepDraftDone {
        index: i32,
        on: bool,
    },
    AddStep {
        after: Option<i32>,
    },
    RemoveStep {
        index: i32,
    },
    MoveStep {
        index: i32,
        direction: i32,
    },
    RenameList {
        id: i64,
    },
    DeleteListCard {
        id: i64,
    },
    MoveList {
        id: i64,
        direction: i32,
    },
    MoveListTo {
        id: i64,
        slot: i32,
    },
    SetListColor {
        id: i64,
        color: &'a str,
    },
    ListEditorName {
        text: &'a str,
    },
    PickSwatch {
        color: &'a str,
    },
    ChooseTarget {
        id: i64,
    },
    ReminderSnooze {
        choice: &'a str,
    },
    SavePosition {
        offset: i32,
        top: i32,
    },
    /// The island window's state. Sent before anything that reads it.
    WindowState {
        visible: bool,
        paused: bool,
        hidden: bool,
        full_screen: bool,
        expanded: bool,
    },
    /// A reason to keep the face quiet: `PanelOpen`, `Hidden`, `Paused`, ...
    Suppress {
        reason: &'a str,
        on: bool,
    },
    RequestFace {
        name: &'a str,
    },
    TogglePause,
    Efficiency {
        on: bool,
    },
    KeepFace {
        name: &'a str,
    },
    PreviewPosition {
        offset: i32,
        top: i32,
    },
    SettingsOpen,
    SettingsClose,
    /// One row of a settings page, by the name of the C# property.
    Set {
        key: &'a str,
        value: serde_json::Value,
    },
    Export,
    Import,
    BackupNow,
    Restore,
    OpenDataFolder,
    DeleteAllBackups,
    Reset,
    ClearAllCompleted,
    OpenLink {
        url: &'a str,
    },
    CheckUpdates,
    OpenUpdatePage,
    SkipUpdate,
    RebindHotkey {
        text: &'a str,
    },
    NewList,
    EditList {
        id: i64,
    },
    ListUp {
        id: i64,
    },
    ListDown {
        id: i64,
    },
    DeleteList {
        id: i64,
    },
    /// A button on the reminder pill: which pill, and the button's position.
    AlertAction {
        alert: i32,
        index: i32,
    },
    /// A reminder that was waiting behind the pill when the panel opened: the panel says it instead.
    AlertHandedOver {
        alert: i32,
    },
    /// The mouse came onto the small face.
    Hover,
    /// The mouse was used on the island: the companion is awake.
    Interaction,
    /// Ends the face that is showing.
    FaceEnd,
    /// The panel is to open on this list (`None`: where it was).
    ShowList {
        id: Option<i64>,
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
    /// Scenario only (test builds): the managed memory after a full collection, and how many objects the panel watches.
    TestMemory,
    /// Scenario only: the answers of `tools\parity`, about the database in `root`.
    TestParity {
        root: &'a str,
    },
    /// The ids of the rows a row can be dragged among.
    GroupIds {
        id: i64,
    },
    CanMoveList {
        id: i64,
        direction: i32,
    },
    /// Which way the panel opens, and how tall it may be there (DIPs).
    Opening {
        height: f64,
    },
    /// Width of the reminder pill, in the island's design units.
    AlertWidth,
    /// Where the window and the pill go; physical pixels, the pill in DIPs.
    Place {
        expanded: bool,
        open_up: bool,
        /// A wider window, for the reminder pill (DIPs).
        #[serde(skip_serializing_if = "Option::is_none")]
        width: Option<f64>,
    },
    /// Where a dragged pill would land.
    Snap {
        left: f64,
        top: f64,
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
    /// A face to show, or (`ended`) the end of the one showing.
    Face {
        name: String,
        small: bool,
        ended: bool,
        /// It is the face for the mouse, not one that popped up.
        #[serde(default)]
        hover: bool,
    },
    Sleepy {
        on: bool,
    },
    /// The companion's next small movement.
    Life {
        #[serde(rename = "move")]
        movement: String,
        small: bool,
    },
    Motion {
        reduced: bool,
        animations: bool,
    },
    /// Every setting, by the C# key.
    Settings {
        values: std::collections::BTreeMap<String, String>,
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
    /// The add box refused an empty task.
    Shake,
    /// The search box should take the keyboard.
    FocusSearch,
    /// The state of the settings pages, while they are open.
    SettingsPage(Box<SettingsPage>),
    Woke {
        count: i32,
    },
}

/// The panel as it should look now. `brain/Wire.cs` has the same shapes; `brain/BINDINGS.md` says what each is for.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct Panel {
    pub pill: Pill,
    pub header: Header,
    pub chips: Vec<Chip>,
    /// `Active`, `Completed` or `All`.
    pub filter: String,
    pub scope: Scope,
    pub quick_add: QuickAdd,
    /// The date understood from the add box.
    pub typed_date: Option<String>,
    pub footer: Footer,
    pub empty: Option<Empty>,
    pub search: Search,
    pub rows: Vec<Row>,
    pub bars: Bars,
    pub card: Option<Card>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Pill {
    pub text: String,
    pub fraction: f64,
    pub all_done: bool,
    pub has_overdue: bool,
    pub top_task: Option<String>,
    pub top_task_color: String,
    #[serde(default)]
    pub update: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Header {
    pub outstanding: i32,
    pub all_done: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Chip {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub count: i32,
    pub selected: bool,
    pub is_all: bool,
    pub is_today: bool,
    pub built_in: bool,
    pub can_move_left: bool,
    pub can_move_right: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Scope {
    pub list_id: i64,
    pub can_reorder: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct QuickAdd {
    pub text: String,
    pub priority: String,
    pub show_list: bool,
    pub list_id: i64,
    pub list_name: String,
    pub list_color: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Footer {
    pub text: String,
    pub fraction: f64,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Empty {
    pub title: String,
    pub hint: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Search {
    pub on: bool,
    pub text: String,
}

/// A highlighted part of a text, in UTF-16 units as C# counts them.
#[derive(Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Range {
    pub start: usize,
    pub length: usize,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Step {
    pub id: i64,
    pub title: String,
    pub done: bool,
    pub marks: Vec<Range>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Row {
    pub id: i64,
    pub title: String,
    pub marks: Vec<Range>,
    pub done: bool,
    pub priority: String,
    pub list_name: String,
    pub list_color: String,
    pub show_list: bool,
    pub show_meta: bool,
    pub due: Option<String>,
    pub overdue: bool,
    pub snooze: Option<String>,
    pub repeat: Option<String>,
    /// The Today view's group heading above this row, or empty.
    pub heading: String,
    /// True once: the row arrives with its enter movement.
    pub play_enter: bool,
    pub has_steps: bool,
    pub steps_label: String,
    pub steps_name: String,
    pub expanded: bool,
    pub steps: Vec<Step>,
    /// The edit form, while this row is being edited.
    pub edit: Option<EditForm>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct ListChoice {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub selected: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Repeat {
    pub label: String,
    pub selected: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Draft {
    pub id: i64,
    pub title: String,
    pub done: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct EditForm {
    pub title: String,
    pub notes: String,
    pub date: Option<String>,
    pub date_text: String,
    pub time: String,
    pub priority: String,
    pub lists: Vec<ListChoice>,
    pub repeats: Vec<Repeat>,
    pub steps: Vec<Draft>,
    pub error: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct UndoBar {
    pub text: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct NoticeBar {
    pub text: String,
    pub error: bool,
    pub action: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct ReminderBar {
    pub text: String,
    pub can_done: bool,
    pub can_snooze: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct FocusBar {
    pub task_id: i64,
    pub title: String,
    pub list_id: i64,
    pub paused: bool,
    /// When it ends, in Unix milliseconds.
    pub ends_ms: i64,
    /// What is left while paused.
    pub left_seconds: f64,
    pub planned_minutes: i32,
    /// Whole minutes left, how much of the ring is full, and the words for the pill.
    #[serde(default)]
    pub minutes: i32,
    #[serde(default)]
    pub fraction: f64,
    #[serde(default)]
    pub words: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Bars {
    pub undo: Option<UndoBar>,
    pub notice: Option<NoticeBar>,
    pub reminder: Option<ReminderBar>,
    pub focus: Option<FocusBar>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Swatch {
    pub color: String,
    pub selected: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct ListEditorCard {
    pub title: String,
    pub confirm: String,
    pub name: String,
    pub color: String,
    pub swatches: Vec<Swatch>,
    pub error: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct DeleteListCard {
    pub question: String,
    pub has_tasks: bool,
    pub move_tasks: bool,
    pub delete_tasks: bool,
    pub move_text: String,
    pub delete_text: String,
    pub targets: Vec<ListChoice>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct ConfirmCard {
    pub title: String,
    pub message: String,
    pub cancel: String,
    pub confirm: String,
    pub danger: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct WeekBar {
    pub letter: String,
    pub count: i32,
    pub height: f64,
    pub today: bool,
    pub label: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct WeekCard {
    pub title: String,
    pub range: String,
    pub headline: String,
    pub excited: bool,
    pub streak: Option<String>,
    pub focus: Option<String>,
    pub note: Option<String>,
    pub can_go_earlier: bool,
    pub can_go_later: bool,
    pub bars: Vec<WeekBar>,
}

/// The card over the panel; at most one is set.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct Card {
    pub list_editor: Option<ListEditorCard>,
    pub delete_list: Option<DeleteListCard>,
    pub confirm: Option<ConfirmCard>,
    pub week: Option<WeekCard>,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct ListRow {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub count_text: String,
    pub can_up: bool,
    pub can_down: bool,
    pub can_delete: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct SettingsPage {
    /// The value of each row, by the name of the C# property.
    pub values: std::collections::BTreeMap<String, serde_json::Value>,
    /// The choices of the rows that are a pick from a list.
    pub options: std::collections::BTreeMap<String, Vec<String>>,
    pub lead_enabled: bool,
    pub alert_options_enabled: bool,
    pub toggle_hotkey: String,
    pub hotkey_warning: String,
    pub hotkey_problem: String,
    pub list_rows: Vec<ListRow>,
    pub can_add_list: bool,
    pub lists_message: String,
    pub data_status: String,
    pub data_status_error: bool,
    pub busy: bool,
    pub last_backup: String,
    pub data_folder: String,
    pub app_version: String,
    pub build_date: String,
    pub runtime: String,
    pub update_status: String,
    pub update_notes: String,
    pub has_update_notes: bool,
    pub can_open_update_page: bool,
    pub can_skip_update: bool,
    pub checking_update: bool,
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
        id: i32,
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
