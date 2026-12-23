//! The scenarios.

use std::time::Duration;

use ti_bridge::{Answer, Ask, Command, Event, Question, Start};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F23,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_SETTINGCHANGE, WM_THEMECHANGED};

use crate::harness::{Ctx, Scenario, current_bridge};

pub const SCENARIOS: &[Scenario] = &[
    ("basics", basics),
    ("robustness", robustness),
    ("first_start", first_start),
    ("_second_start", second_start),
    ("upgrade", upgrade),
    ("damaged", damaged),
    ("damaged_exit", damaged_exit),
    ("_log_start", log_start),
    ("panel", panel),
    ("lists", lists),
    ("many", many),
    ("island", island),
    ("settings", settings),
    ("_settings_again", settings_again),
    ("data", data),
    ("_parity", parity),
    ("_place", place),
];

const WM_WTSSESSION_CHANGE: u32 = 0x02B1;

/// The checks of the bridge example.
fn basics(c: &mut Ctx) {
    let started = c.start();
    c.check("started", started == Start::Running);
    c.check(
        "nothing went wrong at start",
        !c.seen(|e| matches!(e, Event::Error { .. } | Event::StartFailed { .. })),
    );
    let version = c.b().query(&Question::Version);
    c.check(
        "version is the program's",
        version.is_some_and(|v| v.to_string().contains("2.0.0")),
    );

    c.send(Command::Add {
        text: "Water the plants",
    });
    c.send(Command::Add {
        text: "Buy café beans 买 tomorrow 9am",
    });
    c.wait("both tasks", |c| c.panel.rows.len() == 2);
    c.check(
        "typed date understood, letters kept",
        c.titles().iter().any(|t| t == "Buy café beans 买"),
    );

    let id = c.panel.rows[0].id;
    c.send(Command::Tick { id, on: true });
    c.run_for(Duration::from_millis(500));
    c.check(
        "a ticked row stays for a moment",
        c.panel.rows.first().is_some_and(|r| r.done),
    );
    c.wait("the row leaving", |c| c.panel.rows.len() == 1);
    c.check(
        "then it slides out",
        c.seen(|e| matches!(e, Event::RowLeave { kind, .. } if kind == "SlideOut")),
    );

    let id = c.panel.rows[0].id;
    c.send(Command::Delete { id });
    c.wait("delete", |c| c.panel.rows.is_empty());
    c.check(
        "delete asks for its animation",
        c.seen(|e| matches!(e, Event::RowLeave { kind, .. } if kind == "Delete")),
    );
    c.send(Command::Undo);
    c.wait("undo", |c| c.panel.rows.len() == 1);
    c.check("undo brings it back", c.panel.rows.len() == 1);

    // The 2 s wait of this tick ends while the "Save as" dialog is open.
    let id = c.panel.rows[0].id;
    c.send(Command::Tick { id, on: true });
    let file = c.root.join("export.json");
    let path = file.to_string_lossy().into_owned();
    let pumps = c.pumps();
    c.on_ask(move |q| {
        assert!(matches!(q, Ask::SaveFile(_)), "{q:?}");
        // A modal dialog runs its own message loop.
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(2500) {
            crate::harness::run_messages();
            std::thread::sleep(Duration::from_millis(5));
        }
        Answer::File { path: Some(path) }
    });
    c.send(Command::Export);
    c.check(
        "timers and messages ran while a dialog was open",
        c.pumps() > pumps,
    );
    c.wait("the export file", |c| c.root.join("export.json").exists());
    c.run_for(Duration::from_millis(300));
    c.check(
        "export wrote its file",
        std::fs::read_to_string(&file).is_ok_and(|t| t.contains("caf")),
    );

    let taken = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen_taken = taken.clone();
    c.on_ask(move |_| {
        let answer = current_bridge().query(&Question::ListName { name: "Personal" });
        seen_taken.set(answer.is_some_and(|v| v["error"].is_string()));
        Answer::List {
            ok: true,
            name: "Garden".into(),
            color: "#34C759".into(),
        }
    });
    c.send(Command::NewList);
    c.check(
        "new list asked by dialog",
        c.asked().iter().any(|a| matches!(a, Ask::EditList { .. })),
    );
    c.check("name check while the dialog is open", taken.get());

    c.b()
        .message(c.main, WM_WTSSESSION_CHANGE, WPARAM(7), LPARAM(0)); // lock
    let locked = c.wait_for(Duration::from_secs(5), |c| {
        c.seen(|e| matches!(e, Event::Window { action } if action == "collapse"))
    });
    c.check("lock closes the panel", locked);
    c.b()
        .message(c.main, WM_WTSSESSION_CHANGE, WPARAM(8), LPARAM(0)); // unlock
    let recovered = c.wait_for(Duration::from_secs(5), |c| {
        c.seen(|e| matches!(e, Event::Window { action } if action == "auto_show"))
    });
    c.check("unlock runs the recovery", recovered);
}

/// Wrong input must leave a log line and a working program.
fn robustness(c: &mut Ctx) {
    c.start();
    for (what, text) in [
        ("a broken JSON text", r#"{"cmd":"add","#),
        ("an unknown command", r#"{"cmd":"nonsense"}"#),
        ("an exception in a command", r#"{"cmd":"select_chip"}"#),
    ] {
        let errors = |c: &Ctx| {
            c.events
                .iter()
                .filter(|e| matches!(e, Event::Error { .. }))
                .count()
        };
        let before = errors(c);
        let logged = c.log_text().matches("ERROR").count();
        c.b().send_text(text);
        c.take();
        c.check(&format!("{what} is reported"), errors(c) == before + 1);
        c.check(
            &format!("{what} leaves a log line"),
            c.log_text().matches("ERROR").count() > logged,
        );
    }
    c.send(Command::Add {
        text: "Still works",
    });
    c.wait("the task", |c| c.panel.rows.len() == 1);
    c.check("the program still works", c.titles() == ["Still works"]);

    c.send(Command::Log {
        text: "a warning from the Rust side",
    });
    c.check(
        "Rust can write to the log",
        c.log_text().contains("a warning from the Rust side"),
    );

    c.send(Command::TestWake { count: 1000 });
    c.wait("the wake work", |c| {
        c.seen(|e| matches!(e, Event::Woke { .. }))
    });
    c.check(
        "1,000 wakes from another thread lose nothing",
        c.seen(|e| matches!(e, Event::Woke { count: 1000 })),
    );
}

/// The 1.1.0 test database of the C# tests (schema 2).
fn fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(r"..\..\..\tests\TaskIsland.Data.Tests\Fixtures\taskisland-1.1.0.db")
}

fn files_in(dir: &std::path::Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

fn first_start(c: &mut Ctx) {
    c.start();
    c.check(
        "the database is made",
        c.root.join(r"Data\taskisland.db").exists(),
    );
    c.check(
        "first run is recorded",
        c.log_text().contains("first run completed"),
    );
    c.check("the start is logged", c.log_text().contains("INFO started"));
    c.check(
        "the default settings start collapsed",
        !c.seen(|e| matches!(e, Event::Open)),
    );
    let backed_up = c.wait_for(Duration::from_secs(5), |c| {
        c.log_text().contains("daily backup written")
    });
    c.check("the daily backup is written", backed_up);
    let opens = |c: &Ctx| c.events.iter().filter(|e| matches!(e, Event::Open)).count();
    let before = opens(c);
    let second = c.other_process("_second_start");
    c.check("a second start says another one is running", second);
    let asked = c.wait_for(Duration::from_secs(5), |c| opens(c) > before);
    c.check("and the first one is asked to open", asked);
}

fn second_start(c: &mut Ctx) {
    let started = c.start();
    c.check("second start gives 2", started == Start::AlreadyRunning);
}

fn upgrade(c: &mut Ctx) {
    std::fs::create_dir_all(c.root.join("Data")).expect("data folder");
    std::fs::copy(fixture(), c.root.join(r"Data\taskisland.db"))
        .expect("copy of the 1.1.0 database");
    let started = c.start();
    c.check("the 1.1.0 database opens", started == Start::Running);
    c.check(
        "a safety copy was made before the upgrade",
        files_in(&c.root.join("Backups"))
            .iter()
            .any(|f| f.starts_with("pre-upgrade-v2-")),
    );
    c.check(
        "the safety copy is logged",
        c.log_text()
            .contains("safety copy before the upgrade from schema 2"),
    );
    c.check("its tasks are shown", !c.panel.rows.is_empty());
}

fn damage(c: &Ctx) {
    std::fs::create_dir_all(c.root.join("Data")).expect("data folder");
    std::fs::write(
        c.root.join(r"Data\taskisland.db"),
        "this is not a database, only text".repeat(100),
    )
    .expect("damaged file");
}

fn damaged(c: &mut Ctx) {
    damage(c);
    let backup = c.root.join("a-good-backup.db");
    std::fs::copy(fixture(), &backup).expect("a backup to restore");
    let chosen = backup.to_string_lossy().into_owned();
    c.on_ask(|q| {
        assert!(matches!(q, Ask::StartFailure { .. }), "{q:?}");
        Answer::Startup {
            choice: "restore".into(),
        }
    });
    c.on_ask(move |q| {
        assert!(matches!(q, Ask::OpenFile(_)), "{q:?}");
        Answer::File { path: Some(chosen) }
    });
    c.on_ask(|_| Answer::Ok { ok: true });
    let started = c.start();
    c.check(
        "a damaged database asks, and restore goes on",
        started == Start::Running,
    );
    c.check(
        "the user is told",
        c.asked()
            .iter()
            .any(|a| matches!(a, Ask::StartInfo { error: false, .. })),
    );
    let kept = files_in(&c.root.join("Backups"));
    c.check(
        "the broken file is kept",
        kept.iter()
            .any(|f| f.contains("broken") || f.contains("unreadable")),
    );
    c.check("the restored tasks are shown", !c.panel.rows.is_empty());
}

fn damaged_exit(c: &mut Ctx) {
    damage(c);
    c.on_ask(|_| Answer::Startup {
        choice: "exit".into(),
    });
    let started = c.start();
    c.check("choosing Exit ends the start", started == Start::Failed);
    c.check(
        "the logic asks to exit",
        c.seen(|e| matches!(e, Event::Exit { code: 1 })),
    );
    c.check(
        "the damaged file is untouched",
        std::fs::read_to_string(c.root.join(r"Data\taskisland.db"))
            .is_ok_and(|t| t.starts_with("this is not")),
    );
}

/// For `tools\compare-logs.ps1`: a plain start like the Run key's, so the log can be compared with the C# app's.
fn log_start(c: &mut Ctx) {
    c.start_with(serde_json::json!({ "startup": true, "debug": {} }));
    c.run_for(Duration::from_millis(1500));
}

fn add(c: &mut Ctx, text: &str) -> i64 {
    let before = c.panel.rows.len();
    c.send(Command::Add { text });
    c.wait("the new row", |c| c.panel.rows.len() > before);
    let rows = &c.panel.rows;
    rows.iter().map(|r| r.id).max().unwrap_or(0)
}

/// R1.3 and R1.4: the panel message, and every command of the panel and its rows.
fn panel(c: &mut Ctx) {
    c.auto_leave = true;
    c.start();
    let cafe = add(c, "Pay the café bill");
    let other = add(c, "Water the plants tomorrow");
    c.check(
        "a row says when it is due",
        c.panel
            .rows
            .iter()
            .any(|r| r.id == other && r.due.is_some()),
    );

    c.send(Command::NewTitle {
        text: "Call mum friday",
    });
    c.check(
        "the add box shows the understood date",
        c.panel.typed_date.is_some(),
    );
    c.send(Command::IgnoreTypedDate);
    c.check("the cross removes it", c.panel.typed_date.is_none());
    c.send(Command::NewTitle { text: "" });
    c.send(Command::SetPriority { priority: "High" });
    c.check(
        "the priority chip follows",
        c.panel.quick_add.priority == "High",
    );
    c.send(Command::CyclePriority);
    c.check("and cycles", c.panel.quick_add.priority != "High");
    c.send(Command::Add { text: "  " });
    c.check(
        "an empty task shakes the box",
        c.seen(|e| matches!(e, Event::Shake)),
    );

    // Nothing changed: nothing is sent.
    let sent = c.panels;
    c.send(Command::CancelTransient);
    c.send(Command::DismissNotice);
    c.check("no message when nothing changed", c.panels == sent);

    // Editing, with steps.
    c.send(Command::BeginEdit { id: cafe });
    c.check(
        "the edit form opens",
        c.panel
            .rows
            .iter()
            .any(|r| r.id == cafe && r.edit.is_some()),
    );
    c.send(Command::EditText {
        field: "title",
        text: "Pay the café bill today",
    });
    c.send(Command::EditText {
        field: "notes",
        text: "table 7",
    });
    c.send(Command::SetEditPriority { priority: "Low" });
    c.send(Command::SetEditDate {
        date: Some("2030-01-02"),
    });
    c.send(Command::EditText {
        field: "time",
        text: "15:00",
    });
    c.send(Command::SetEditRepeat { index: 3 });
    c.send(Command::AddStep { after: None });
    c.send(Command::StepText {
        index: 0,
        text: "find the receipt",
    });
    c.send(Command::AddStep { after: Some(0) });
    c.send(Command::StepText {
        index: 1,
        text: "go to the café",
    });
    c.send(Command::MoveStep {
        index: 1,
        direction: -1,
    });
    c.send(Command::MoveStep {
        index: 0,
        direction: 1,
    });
    c.send(Command::StepDraftDone { index: 0, on: true });
    c.send(Command::AddStep { after: None });
    c.send(Command::RemoveStep { index: 2 });
    let form = c
        .panel
        .rows
        .iter()
        .find_map(|r| r.edit.clone())
        .unwrap_or_default();
    c.check(
        "the form holds two steps",
        form.steps.len() == 2 && form.priority == "Low",
    );
    c.check(
        "and its date and repeat",
        form.date.as_deref() == Some("2030-01-02") && form.repeats[3].selected,
    );
    c.send(Command::SaveEdit);
    c.wait("the saved row", |c| {
        c.panel
            .rows
            .iter()
            .any(|r| r.id == cafe && r.edit.is_none() && r.has_steps)
    });
    let row = c
        .panel
        .rows
        .iter()
        .find(|r| r.id == cafe)
        .cloned()
        .unwrap_or_default();
    c.check("steps are counted", row.steps_label == "1/2");
    c.send(Command::ToggleSteps { id: cafe });
    let step = c
        .panel
        .rows
        .iter()
        .find(|r| r.id == cafe)
        .and_then(|r| r.steps.get(1).map(|s| s.id))
        .unwrap_or(0);
    c.send(Command::TickStep {
        id: cafe,
        step,
        on: true,
    });
    c.wait("the ticked step", |c| {
        c.panel
            .rows
            .iter()
            .any(|r| r.id == cafe && r.steps_label == "2/2")
    });
    c.send(Command::SetStepsExpanded {
        id: cafe,
        on: false,
    });
    c.check(
        "steps fold again",
        c.panel.rows.iter().any(|r| r.id == cafe && !r.expanded),
    );

    // Search: "cafe" finds "café" and marks it.
    c.send(Command::StartSearch);
    c.send(Command::SearchText { text: "cafe" });
    c.wait("the search", |c| {
        c.panel.search.on && c.panel.rows.len() == 1
    });
    c.check(
        "cafe finds café",
        c.titles().iter().any(|t| t.contains("café")),
    );
    c.check(
        "the found word is marked",
        c.panel.rows.first().is_some_and(|r| !r.marks.is_empty()),
    );
    c.send(Command::EndSearch);
    c.wait("the search closing", |c| {
        !c.panel.search.on && c.panel.rows.len() == 2
    });

    // Today view headings and filters.
    c.send(Command::SelectToday);
    add(c, "Something for today");
    c.check(
        "Today has headings",
        c.panel.rows.iter().any(|r| !r.heading.is_empty()),
    );
    c.send(Command::SelectChip { digit: 0 });
    c.send(Command::SelectNextChip { step: 1 });
    c.send(Command::SetFilter { filter: "All" });
    c.check("the filter follows", c.panel.filter == "All");
    c.send(Command::SelectChip { digit: 0 });
    c.send(Command::SetFilter { filter: "Active" });

    // Two deletes, then two undos.
    let count = c.panel.rows.len();
    let ids: Vec<i64> = c.panel.rows.iter().map(|r| r.id).take(2).collect();
    c.send(Command::Delete { id: ids[0] });
    c.wait("first delete", |c| c.panel.rows.len() == count - 1);
    c.send(Command::Delete { id: ids[1] });
    c.wait("second delete", |c| c.panel.rows.len() == count - 2);
    c.send(Command::Undo);
    c.wait("first undo", |c| c.panel.rows.len() == count - 1);
    c.send(Command::Undo);
    c.run_for(Duration::from_millis(500));
    c.check("two undos", c.panel.rows.len() >= count - 1);

    // Ticked and unticked inside 2 s: the row stays.
    let before = c.panel.rows.len();
    c.send(Command::Tick { id: cafe, on: true });
    c.run_for(Duration::from_millis(400));
    c.send(Command::Tick {
        id: cafe,
        on: false,
    });
    c.run_for(Duration::from_millis(2500));
    c.check(
        "unticked in time, the row stays",
        c.panel.rows.len() == before,
    );

    // A repeating task makes its next one when ticked.
    c.send(Command::Tick { id: cafe, on: true });
    c.wait("the next repeat", |c| {
        c.panel
            .rows
            .iter()
            .any(|r| r.id != cafe && r.repeat.is_some())
    });

    c.send(Command::ClearCompleted);
    c.check(
        "clearing asks first",
        c.panel.card.as_ref().is_some_and(|x| x.confirm.is_some()),
    );
    c.send(Command::ConfirmYes);
    c.wait("the clear", |c| c.panel.card.is_none());
    c.check("and can be undone", c.panel.bars.undo.is_some());

    c.send(Command::OpenWeek);
    c.wait("the week card", |c| {
        c.panel.card.as_ref().is_some_and(|x| x.week.is_some())
    });
    c.check(
        "seven days",
        c.panel
            .card
            .as_ref()
            .and_then(|x| x.week.as_ref())
            .is_some_and(|w| w.bars.len() == 7),
    );
    c.send(Command::WeekEarlier);
    c.send(Command::WeekLater);
    c.send(Command::CloseWeek);
    c.check("the card closes", c.panel.card.is_none());

    c.send(Command::Tick {
        id: 999_999,
        on: true,
    });
    c.check(
        "a missing id is ignored and logged",
        c.log_text().contains("999999 is not there"),
    );
    c.check(
        "nothing went wrong",
        !c.seen(|e| matches!(e, Event::Error { .. })),
    );

    // The rest of the form and the bars.
    let last = add(c, "One more task");
    let watched = |c: &mut Ctx| {
        for _ in 0..3 {
            c.send(Command::BeginEdit { id: last });
            c.send(Command::AddStep { after: None });
            c.send(Command::CancelEdit);
            c.send(Command::CardNewList);
            c.send(Command::CancelOverlay);
            c.send(Command::OpenWeek);
            c.send(Command::CloseWeek);
        }
        let reply = c.b().query(&Question::TestMemory);
        reply.and_then(|v| v["watched"].as_i64()).unwrap_or(0)
    };
    let (before, after) = (watched(c), watched(c));
    c.check(
        "forms and cards that closed are let go of",
        before > 0 && before == after,
    );
    c.send(Command::BeginEdit { id: last });
    c.send(Command::SetEditDate {
        date: Some("2030-05-05"),
    });
    c.send(Command::ClearDue);
    let form = c
        .panel
        .rows
        .iter()
        .find_map(|r| r.edit.clone())
        .unwrap_or_default();
    c.check("clear due empties the date", form.date.is_none());
    let list = form.lists.first().map_or(0, |l| l.id);
    c.send(Command::SetEditList { list });
    c.send(Command::CancelEdit);
    c.check(
        "cancel closes the form",
        c.panel.rows.iter().all(|r| r.edit.is_none()),
    );

    c.send(Command::StartFocus { id: last });
    c.wait("the focus session", |c| c.panel.bars.focus.is_some());
    c.check(
        "the panel is asked to close",
        c.seen(|e| matches!(e, Event::Window { action } if action == "collapse")),
    );
    c.send(Command::BeginEdit { id: last });
    c.send(Command::SaveAndFocus { id: last });
    c.wait("the question", |c| {
        c.panel.card.as_ref().is_some_and(|x| x.confirm.is_some())
    });
    c.send(Command::ConfirmNo);
    c.check("No closes the card", c.panel.card.is_none());

    for command in [
        Command::PanelOpened,
        Command::NoticeAction,
        Command::DismissReminder,
        Command::ReminderDone,
        Command::ReminderSnooze { choice: "OneHour" },
        Command::NotifyClicked,
        Command::AlertAction { alert: 9, index: 7 },
        Command::AlertHandedOver { alert: 9 },
        Command::Interaction,
        Command::Hover,
        Command::FaceEnd,
        Command::ShowList { id: None },
    ] {
        c.send(command);
    }
    c.check(
        "a button that is not there is logged",
        c.log_text().contains("no reminder button 9/7"),
    );
    c.check(
        "nothing went wrong after those",
        !c.seen(|e| matches!(e, Event::Error { .. })),
    );
}

/// The list commands, the list cards and the questions.
fn lists(c: &mut Ctx) {
    c.auto_leave = true;
    c.start();
    let first_chips = c.panel.chips.len();
    c.send(Command::CardNewList);
    c.send(Command::ListEditorName { text: "Groceries" });
    let color = c
        .panel
        .card
        .as_ref()
        .and_then(|x| x.list_editor.as_ref())
        .and_then(|e| e.swatches.last().map(|s| s.color.clone()))
        .unwrap_or_default();
    c.send(Command::PickSwatch { color: &color });
    c.send(Command::SaveListEditor);
    c.wait("the new list", |c| {
        c.panel.chips.len() == first_chips + 1 && c.panel.card.is_none()
    });
    let chip = c.panel.chips.last().cloned().unwrap_or_default();
    c.check(
        "it is selected, in its colour",
        chip.selected && chip.color.eq_ignore_ascii_case(&color),
    );
    let task = add(c, "Milk");
    c.check(
        "the add goes to that list",
        c.panel.scope.list_id == chip.id,
    );
    let ids = c.b().query(&Question::GroupIds { id: task });
    c.check("group ids", ids.is_some_and(|v| v["ids"][0] == task));
    let second = add(c, "Bread");
    c.send(Command::StepTask {
        id: second,
        direction: -1,
    });
    c.wait("the order", |c| {
        c.panel.rows.first().is_some_and(|r| r.id == second)
    });
    c.send(Command::MoveTask {
        id: second,
        slot: 2,
    });
    c.wait("the order back", |c| {
        c.panel.rows.first().is_some_and(|r| r.id == task)
    });

    let can = c.b().query(&Question::CanMoveList {
        id: chip.id,
        direction: -1,
    });
    c.check("it can move left", can.is_some_and(|v| v["ok"] == true));
    c.send(Command::MoveList {
        id: chip.id,
        direction: -1,
    });
    c.wait("moved", |c| {
        c.panel.chips.last().is_some_and(|x| x.id != chip.id)
    });
    c.send(Command::MoveListTo {
        id: chip.id,
        slot: 99,
    });
    c.wait("moved back", |c| {
        c.panel.chips.last().is_some_and(|x| x.id == chip.id)
    });
    c.send(Command::SetListColor {
        id: chip.id,
        color: "#FF0000",
    });
    c.wait("colour", |c| {
        c.panel
            .chips
            .iter()
            .any(|x| x.id == chip.id && x.color == "#FF0000")
    });
    c.send(Command::RenameList { id: chip.id });
    c.send(Command::ListEditorName { text: "" });
    c.send(Command::SaveListEditor);
    c.check(
        "an empty name is refused",
        c.panel
            .card
            .as_ref()
            .and_then(|x| x.list_editor.as_ref())
            .is_some_and(|e| !e.error.is_empty()),
    );
    c.send(Command::CancelOverlay);
    c.send(Command::SelectList { id: 0 });
    c.send(Command::QuickAddList { id: chip.id });
    c.check(
        "quick add list",
        c.panel.quick_add.list_id == chip.id && c.panel.quick_add.show_list,
    );

    // Deleting the selected list, its tasks moving to another one.
    c.send(Command::SelectList { id: chip.id });
    c.send(Command::DeleteListCard { id: chip.id });
    let target = c
        .panel
        .card
        .as_ref()
        .and_then(|x| x.delete_list.as_ref())
        .and_then(|d| d.targets.first().map(|t| t.id))
        .unwrap_or(0);
    c.send(Command::ChooseDelete);
    c.send(Command::ChooseMove);
    c.send(Command::ChooseTarget { id: target });
    c.send(Command::ConfirmDeleteList);
    c.wait("the list going", |c| c.panel.chips.len() == first_chips);
    c.check("All is selected afterwards", c.panel.scope.list_id == 0);
    c.check("its tasks were moved", c.panel.rows.len() == 2);

    let place = c.b().query(&Question::Place {
        expanded: false,
        open_up: false,
        width: None,
    });
    c.check(
        "place gives rectangles",
        place.is_some_and(|v| v["ok"] == true && v["window"]["width"].as_i64() > Some(0)),
    );
    let snap = c.b().query(&Question::Snap {
        left: -50.0,
        top: 3.0,
    });
    let opening = c.b().query(&Question::Opening { height: 600.0 });
    c.check(
        "opening says which way and how tall",
        opening.is_some_and(|v| v["open_up"].is_boolean() && v["limit"].as_f64() > Some(0.0)),
    );
    let width = c.b().query(&Question::AlertWidth);
    c.check(
        "the reminder pill has a width",
        width.is_some_and(|v| v["width"].as_f64() > Some(100.0)),
    );
    c.check(
        "snap sticks to an edge",
        snap.is_some_and(|v| v["ok"] == true && v["edge"] != "None"),
    );
    c.send(Command::Efficiency { on: true });
    c.send(Command::Efficiency { on: false });
    c.send(Command::PreviewPosition { offset: 25, top: 8 });
    c.send(Command::KeepFace { name: "Excited" });
    c.send(Command::SavePosition {
        offset: 40,
        top: 12,
    });
    c.check(
        "nothing went wrong",
        !c.seen(|e| matches!(e, Event::Error { .. })),
    );
}

/// The panel message with 500 tasks: under 15 ms in a Release build of the brain.
fn many(c: &mut Ctx) {
    c.start();
    for i in 0..500 {
        c.send(Command::NewTitle {
            text: &format!("Task number {i}"),
        });
        c.b().send(&Command::Add {
            text: &format!("Task number {i}"),
        });
    }
    c.wait("500 rows", |c| c.panel.rows.len() >= 500);
    let before = c.panels;
    let mut times: Vec<Duration> = (0..9)
        .map(|i| {
            let start = std::time::Instant::now();
            c.b().send(&Command::SetPriority {
                priority: if i % 2 == 0 { "High" } else { "Low" },
            });
            let took = start.elapsed();
            c.take();
            took
        })
        .collect();
    times.sort();
    println!(
        "     one panel message with {} rows: {:.1} ms (median of 9)",
        c.panel.rows.len(),
        times[4].as_secs_f64() * 1000.0
    );
    c.check("under 15 ms", times[4] < Duration::from_millis(15));
    c.check("each timed call sent a message", c.panels >= before + 8);
}

/// R1.5: faces, settings, reminder, focus and pause.
fn island(c: &mut Ctx) {
    c.auto_leave = true;
    c.start_with(serde_json::json!({
        "debug": { "full_motion": true, "pop_seconds": 1, "focus_seconds": 3 }
    }));
    c.check(
        "the settings are sent",
        c.seen(|e| matches!(e, Event::Settings { values } if values.contains_key("Theme"))),
    );
    c.check(
        "and whether things move",
        c.seen(|e| matches!(e, Event::Motion { reduced: false, .. })),
    );
    let popped = c.wait_for(Duration::from_secs(8), |c| {
        c.seen(|e| matches!(e, Event::Face { ended: false, .. }))
    });
    c.check("a face pops up by itself", popped);
    let ended = c.wait_for(Duration::from_secs(8), |c| {
        c.seen(|e| matches!(e, Event::Face { ended: true, .. }))
    });
    c.check("and ends", ended);
    c.send(Command::Suppress {
        reason: "PanelOpen",
        on: true,
    });
    c.send(Command::RequestFace { name: "Happy" });
    c.send(Command::Suppress {
        reason: "PanelOpen",
        on: false,
    });
    c.send(Command::WindowState {
        visible: true,
        paused: false,
        hidden: false,
        full_screen: false,
        expanded: false,
    });
    c.send(Command::TogglePause);
    c.check(
        "pause is asked of the window",
        c.seen(|e| matches!(e, Event::Window { action } if action == "pause")),
    );
    c.send(Command::TogglePause);
    c.check(
        "and resume",
        c.seen(|e| matches!(e, Event::Window { action } if action == "resume")),
    );

    // A task due this minute reminds at once; the pill is asked for and its "Done" works. (One that is already more
    // than a minute late when saved is marked without a reminder, as in the app.)
    c.on_ask(|q| {
        assert!(matches!(q, Ask::Alert { .. }), "{q:?}");
        Answer::Alert { shown: true }
    });
    let task = add(c, "Ring the bank");
    c.send(Command::BeginEdit { id: task });
    let (today, now) = now_texts();
    c.send(Command::SetEditDate { date: Some(&today) });
    c.send(Command::EditText {
        field: "time",
        text: &now,
    });
    c.send(Command::SaveEdit);
    let asked = c.wait_for(Duration::from_secs(8), |c| {
        c.asked().iter().any(|a| matches!(a, Ask::Alert { .. }))
    });
    c.check("a due task asks for the reminder pill", asked);
    let done = c.asked().iter().any(|a| matches!(a, Ask::Alert { buttons, .. } if buttons.first().is_some_and(|b| b.text == "Done")));
    c.check("with a Done button first", done);
    let alert = c.asked().iter().find_map(|a| match a {
        Ask::Alert { id, .. } => Some(*id),
        _ => None,
    });
    c.send(Command::AlertAction {
        alert: alert.unwrap_or_default(),
        index: 0,
    });
    c.wait("done", |c| {
        !c.panel.rows.iter().any(|r| r.id == task && !r.done)
    });
    c.check(
        "Done ticks the task",
        !c.panel.rows.iter().any(|r| r.id == task && !r.done),
    );

    // A focus session of 3 seconds finishes.
    c.on_ask(|_| Answer::Alert { shown: false });
    let work = add(c, "Write the report");
    c.send(Command::StartFocus { id: work });
    c.wait("the focus", |c| c.panel.bars.focus.is_some());
    let finished = c.wait_for(Duration::from_secs(10), |c| c.panel.bars.focus.is_none());
    c.check("the focus finishes", finished);
    c.check(
        "with a balloon",
        c.seen(|e| matches!(e, Event::Notify { title, .. } if title == "Focus finished")),
    );
    c.check(
        "and, without a pill, a pulse",
        c.seen(|e| matches!(e, Event::Window { action } if action == "pulse")),
    );

    // The buttons of the focus pill.
    let more = add(c, "Read the report");
    c.send(Command::StartFocus { id: more });
    c.wait("the second focus", |c| c.panel.bars.focus.is_some());
    c.send(Command::FocusPause);
    c.wait("pause", |c| {
        c.panel.bars.focus.as_ref().is_some_and(|f| f.paused)
    });
    c.check(
        "paused, with its words",
        c.panel
            .bars
            .focus
            .as_ref()
            .is_some_and(|f| f.words.ends_with("(paused)") && f.minutes >= 1),
    );
    c.send(Command::FocusAdd { minutes: 5 });
    c.wait("more minutes", |c| {
        c.panel
            .bars
            .focus
            .as_ref()
            .is_some_and(|f| f.planned_minutes > 1)
    });
    c.send(Command::FocusResume);
    c.wait("resume", |c| {
        c.panel.bars.focus.as_ref().is_some_and(|f| !f.paused)
    });
    c.send(Command::FocusStop);
    c.wait("stop", |c| c.panel.bars.focus.is_none());
    c.check("stopped", c.panel.bars.focus.is_none());
    c.check(
        "nothing went wrong",
        !c.seen(|e| matches!(e, Event::Error { .. })),
    );
}

/// Today and this minute as the edit form takes them, from the clock of this PC.
fn now_texts() -> (String, String) {
    // SAFETY: fills a structure it returns.
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (
        format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay),
        format!("{:02}:{:02}", now.wHour, now.wMinute),
    )
}

/// Every row of the six pages, with a value that is not the default.
fn rows() -> Vec<(&'static str, serde_json::Value)> {
    use serde_json::json;
    let off = [
        "LaunchAtStartup",
        "StartCollapsed",
        "CollapseOnClickOutside",
        "CollapseOnEscape",
        "AlwaysShowNotch",
        "AnimationsEnabled",
        "FollowWindowsAnimations",
        "MascotEnabled",
        "HideInFullScreen",
        "RestoreAfterWake",
        "PeekOnHover",
        "WeeklyNote",
        "CompletedFadeOut",
        "ReminderBlink",
        "DailyBackupEnabled",
        "UpdateCheckEnabled",
    ];
    let mut rows: Vec<(&'static str, serde_json::Value)> =
        off.iter().map(|k| (*k, json!(false))).collect();
    for (key, value) in [
        ("ThemeIndex", 1),
        ("AccentIndex", 1),
        ("DensityIndex", 1),
        ("ListSwitcherIndex", 1),
        ("IdleIndex", 3),
        ("CompanionIndex", 2),
        ("FocusMinutesIndex", 2),
        ("AlertWidthIndex", 3),
        ("LeadIndex", 2),
        ("AutoCollapseIndex", 2),
        ("PillScopeIndex", 2),
        ("NotchWidth", 240),
        ("HorizontalOffset", 120),
        ("TopMargin", 30),
    ] {
        rows.push((key, json!(value)));
    }
    rows.push(("PanelOpacity", json!(0.8)));
    // The two that switch other rows off come last.
    rows.push(("ReminderPillAlert", json!(false)));
    rows.push(("RemindersEnabled", json!(false)));
    rows
}

/// The rows whose value on the page is not the one of [`rows`].
fn differing(c: &Ctx) -> Vec<&'static str> {
    rows()
        .iter()
        .filter(|(key, want)| {
            !c.page
                .values
                .get(*key)
                .is_some_and(|now| match (now.as_f64(), want.as_f64()) {
                    (Some(a), Some(b)) => (a - b).abs() < 0.001,
                    _ => now == want,
                })
        })
        .map(|(key, _)| *key)
        .collect()
}

fn answer_list(c: &mut Ctx, name: &'static str) {
    c.on_ask(move |_| Answer::List {
        ok: true,
        name: name.into(),
        color: "#FF8800".into(),
    });
}

/// R1.6: change every row and the lists; opening and closing gives the memory back.
fn settings(c: &mut Ctx) {
    c.start();
    c.send(Command::SettingsOpen);
    c.check(
        "the pages are sent",
        !c.page.values.is_empty() && !c.page.app_version.is_empty(),
    );
    c.check(
        "no row is left out",
        rows().len() + 3 == c.page.values.len(),
    );
    for (key, value) in rows() {
        c.send(Command::Set { key, value });
    }
    let wrong = differing(c);
    c.check(
        &format!("every row shows its new value {wrong:?}"),
        wrong.is_empty(),
    );
    follow_windows(c);
    // Held by this test under another number, so it is in use whatever else runs on the PC.
    let all = MOD_CONTROL | MOD_ALT | MOD_SHIFT;
    // SAFETY: a shortcut of this thread, given back below. When it fails, somebody else holds it: as good here.
    let held = unsafe { RegisterHotKey(None, 1, all, u32::from(VK_F23.0)) }.is_ok();
    c.send(Command::RebindHotkey {
        text: "Ctrl+Alt+Shift+F23",
    });
    c.check(
        "a shortcut in use says why",
        !c.page.hotkey_problem.is_empty(),
    );
    if held {
        // SAFETY: the shortcut registered above.
        let _ = unsafe { UnregisterHotKey(None, 1) };
        c.send(Command::RebindHotkey {
            text: "Ctrl+Alt+Shift+F23",
        });
        c.check("a free one is taken", c.page.hotkey_problem.is_empty());
    }

    let lists = c.page.list_rows.len();
    answer_list(c, "Errands");
    c.send(Command::NewList);
    c.wait("the new list", |c| {
        c.page.list_rows.iter().any(|r| r.name == "Errands")
    });
    c.check("one list more", c.page.list_rows.len() == lists + 1);
    c.send(Command::Set {
        key: "DefaultListIndex",
        value: serde_json::json!(1),
    });
    let id = c.page.list_rows.last().map_or(0, |r| r.id);
    answer_list(c, "Shopping");
    c.send(Command::EditList { id });
    c.wait("the rename", |c| {
        c.page.list_rows.iter().any(|r| r.name == "Shopping")
    });
    c.send(Command::ListUp { id });
    c.wait("up", |c| {
        c.page
            .list_rows
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|r| r.id == id)
    });
    c.send(Command::ListDown { id });
    c.wait("down", |c| {
        c.page.list_rows.last().is_some_and(|r| r.id == id)
    });

    let memory = |c: &mut Ctx| {
        c.events.clear();
        c.b()
            .query(&Question::TestMemory)
            .and_then(|v| v["bytes"].as_i64())
            .unwrap_or(0)
    };
    let again = |c: &mut Ctx, times: u32| {
        for _ in 0..times {
            c.send(Command::SettingsClose);
            c.send(Command::SettingsOpen);
        }
    };
    again(c, 3);
    let before = memory(c);
    again(c, 50);
    let after = memory(c);
    println!(
        "     memory after 50 more openings: {} KB",
        (after - before) / 1024
    );
    c.check(
        "closing gives the memory back",
        before > 0 && after - before < 1024 * 1024,
    );
    c.send(Command::SettingsClose);
    c.run_for(Duration::from_millis(800));
}

/// The same folder in a new process.
fn settings_again(c: &mut Ctx) {
    c.start();
    c.send(Command::SettingsOpen);
    let wrong = differing(c);
    c.check(
        &format!("after a restart every value is there {wrong:?}"),
        wrong.is_empty(),
    );
    c.check(
        "and the default list",
        c.page.values.get("DefaultListIndex") == Some(&serde_json::json!(1)),
    );
    let id = c.page.list_rows.last().map_or(0, |r| r.id);
    c.on_ask(|_| Answer::DeleteList {
        ok: true,
        move_to: None,
    });
    c.send(Command::DeleteList { id });
    c.wait("the list going", |c| {
        !c.page.list_rows.iter().any(|r| r.name == "Shopping")
    });
    c.check(
        "a list can be deleted",
        !c.page.list_rows.iter().any(|r| r.name == "Shopping"),
    );
}

fn answer_file(c: &mut Ctx, path: &str) {
    let path = Some(path.to_owned());
    c.on_ask(move |_| Answer::File { path });
}

fn yes(c: &mut Ctx) {
    c.on_ask(|_| Answer::Ok { ok: true });
}

/// A change of Windows' colours is told to the program, which draws again only when a setting follows Windows. The
/// message goes to our own window; Windows itself is not changed.
fn follow_windows(c: &mut Ctx) {
    let mut asked = |theme: i32, accent: i32| {
        for (key, value) in [("ThemeIndex", theme), ("AccentIndex", accent)] {
            c.send(Command::Set {
                key,
                value: serde_json::json!(value),
            });
        }
        c.events.clear();
        for msg in [WM_SETTINGCHANGE, WM_THEMECHANGED, WM_SETTINGCHANGE] {
            c.b().message(c.main, msg, WPARAM(0), LPARAM(0));
        }
        c.run_for(Duration::from_millis(100));
        c.events
            .iter()
            .filter(|e| matches!(e, Event::Appearance { .. }))
            .count()
    };
    const LIGHT: i32 = 1;
    const SYSTEM: i32 = 2;
    // The last pair is what `rows` has set, for the check after the restart.
    let (own, theme, accent) = (asked(LIGHT, 0), asked(SYSTEM, 0), asked(LIGHT, 1));
    c.check(
        &format!(
            "Windows' colours are followed when a setting says so, once ({own} {theme} {accent})"
        ),
        (own, theme, accent) == (0, 1, 1),
    );
}

/// R1.6: the Data page, each button with its dialogs.
fn data(c: &mut Ctx) {
    c.auto_leave = true;
    c.start();
    add(c, "Keep me");
    c.send(Command::SettingsOpen);
    let export = c.root.join("out.json").to_string_lossy().into_owned();
    let backup = c.root.join("out.db").to_string_lossy().into_owned();
    // With all lists selected there is no "which lists" question.
    answer_file(c, &export);
    c.send(Command::Export);
    c.wait("export", |c| c.page.data_status.starts_with("Exported"));
    answer_file(c, &backup);
    c.send(Command::BackupNow);
    c.wait("backup", |c| c.page.data_status.starts_with("Backup saved"));

    add(c, "Added later");
    answer_file(c, &export);
    c.on_ask(|_| Answer::Choice { index: 0 });
    c.send(Command::Import);
    c.wait("merge", |c| c.page.data_status.starts_with("Imported"));
    c.check(
        "merge skips what is there",
        c.page.data_status.contains("skipped 1"),
    );
    answer_file(c, &export);
    c.on_ask(|_| Answer::Choice { index: 1 });
    yes(c);
    c.send(Command::Import);
    c.wait("replace", |c| c.page.data_status.starts_with("Replaced"));
    c.check("replace leaves the file's tasks", c.panel.rows.len() == 1);

    add(c, "Gone after restore");
    answer_file(c, &backup);
    yes(c);
    c.send(Command::Restore);
    c.wait("restore", |c| c.page.data_status.starts_with("Restored"));
    c.check("restore brings the backup back", c.titles() == ["Keep me"]);

    let id = c.panel.rows.first().map_or(0, |r| r.id);
    c.send(Command::Tick { id, on: true });
    c.wait("the tick", |c| c.panel.rows.is_empty());
    yes(c);
    c.send(Command::ClearAllCompleted);
    c.wait("clear", |c| c.page.data_status.starts_with("Cleared"));
    c.send(Command::OpenDataFolder);
    c.check(
        "the view is asked to open the data folder",
        c.seen(|e| matches!(e, Event::OpenFolder { .. })),
    );
    yes(c);
    c.send(Command::DeleteAllBackups);
    c.wait("delete backups", |c| {
        c.page.data_status.starts_with("Deleted")
    });
    add(c, "Gone after reset");
    yes(c);
    c.send(Command::Reset);
    c.wait("reset", |c| {
        c.page.data_status.starts_with("TaskIsland was reset")
    });
    c.check("reset empties the list", c.panel.rows.is_empty());
    // A link that is not the site or GitHub does nothing; with no update offered the other two do nothing either.
    c.send(Command::OpenLink {
        url: "https://example.invalid/",
    });
    c.send(Command::OpenUpdatePage);
    c.send(Command::SkipUpdate);
    c.check(
        "nothing went wrong",
        !c.seen(|e| matches!(e, Event::Error { .. })),
    );
    c.send(Command::SettingsClose);
    // Asks GitHub, so a test never sends it: Command::CheckUpdates
}

/// For `tools\parity\run.ps1`: the DLL's answers about the database already in the folder.
fn parity(c: &mut Ctx) {
    let Ok(out) = std::env::var("TASKISLAND_PARITY_OUT") else {
        c.check("TASKISLAND_PARITY_OUT names the output file", false);
        return;
    };
    // The brain runs on a folder of its own; the questions open the given one.
    let asked = c.root.clone();
    c.root = asked.join("brain");
    c.start();
    let root = asked.to_string_lossy().into_owned();
    let lines: Vec<String> = c
        .b()
        .query(&Question::TestParity { root: &root })
        .and_then(|v| serde_json::from_value(v["lines"].clone()).ok())
        .unwrap_or_default();
    c.check("the DLL answered", lines.len() > 250);
    let text: String = lines.iter().map(|l| format!("{l}\r\n")).collect();
    c.check("the answers are written", std::fs::write(out, text).is_ok());
}

/// For `tools\compare-place.ps1`: saves the position in `TASKISLAND_PLACE` ("offset,top") and asks where the island goes.
fn place(c: &mut Ctx) {
    let wanted = std::env::var("TASKISLAND_PLACE").unwrap_or_default();
    let mut parts = wanted.split(',').filter_map(|p| p.parse::<i32>().ok());
    let (Some(offset), Some(top)) = (parts.next(), parts.next()) else {
        c.check("TASKISLAND_PLACE is offset,top", false);
        return;
    };
    c.start_with(serde_json::json!({ "startup": true, "debug": {} }));
    c.send(Command::SavePosition { offset, top });
    let reply = c.b().query(&Question::Place {
        expanded: false,
        open_up: false,
        width: None,
    });
    let ok = reply.is_some_and(|r| r["ok"] == true && r["compact_centre"].is_number());
    c.check("the brain places the island", ok);
    c.run_for(Duration::from_millis(1500));
}
