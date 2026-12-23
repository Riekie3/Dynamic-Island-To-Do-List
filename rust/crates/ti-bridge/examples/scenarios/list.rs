//! The scenarios.

use std::time::Duration;

use ti_bridge::{Answer, Ask, Command, Event, Question, Start};
use windows::Win32::Foundation::{LPARAM, WPARAM};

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
        (
            "an exception in a command",
            r#"{"cmd":"tick","id":987654,"on":true}"#,
        ),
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
