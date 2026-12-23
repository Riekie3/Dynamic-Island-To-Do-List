//! The scenarios.

use std::time::Duration;

use ti_bridge::{Answer, Ask, Command, Event, Question, Start};
use windows::Win32::Foundation::{LPARAM, WPARAM};

use crate::harness::{Ctx, Scenario, current_bridge};

pub const SCENARIOS: &[Scenario] = &[("basics", basics), ("robustness", robustness)];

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
