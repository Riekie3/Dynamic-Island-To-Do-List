//! What every scenario needs: the hidden windows, the message loop, the events seen so far and the dialog answers.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use ti_bridge::{
    Answer, Ask, BRIDGE_TIMER_ID, Bridge, Command, Event, Panel, Start, WM_BRIDGE_WAKE,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub type Scenario = (&'static str, fn(&mut Ctx));

/// Answers one dialog. It gets the context's data folder.
pub type Dialog = Box<dyn FnOnce(&Ask) -> Answer>;

thread_local! {
    static BRIDGE: Cell<Option<Bridge>> = const { Cell::new(None) };
    static DIALOGS: RefCell<VecDeque<Dialog>> = const { RefCell::new(VecDeque::new()) };
    static ASKED: RefCell<Vec<Ask>> = const { RefCell::new(Vec::new()) };
    static PUMPS: Cell<u64> = const { Cell::new(0) };
}

pub struct Ctx {
    pub root: PathBuf,
    pub main: HWND,
    pub notice: HWND,
    pub bridge: Option<Bridge>,
    /// Every event so far.
    pub events: Vec<Event>,
    pub panel: Panel,
    /// The latest state of the settings pages.
    pub page: ti_bridge::SettingsPage,
    /// How many `panel` messages arrived.
    pub panels: usize,
    /// Answer `row_leave` at once, as a view without animation would.
    pub auto_leave: bool,
    failed: u32,
    passed: u32,
}

impl Ctx {
    pub fn check(&mut self, what: &str, ok: bool) {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        if ok {
            self.passed += 1;
        } else {
            self.failed += 1;
        }
    }

    pub fn b(&self) -> Bridge {
        self.bridge.expect("the brain is running")
    }

    /// The options of `ti_init` for this data folder; `extra` adds to or replaces them.
    pub fn options(&self, extra: Value) -> Value {
        let mut options = json!({
            "root": self.root, "test_root": true, "version": "2.0.0", "startup": false,
            "hwnd": self.main.0 as isize, "notice_hwnd": self.notice.0 as isize,
            "debug": { "full_motion": true },
        });
        if let (Some(to), Some(from)) = (options.as_object_mut(), extra.as_object()) {
            for (k, v) in from {
                to.insert(k.clone(), v.clone());
            }
        }
        options
    }

    pub fn start(&mut self) -> Start {
        self.start_with(json!({}))
    }

    pub fn start_with(&mut self, extra: Value) -> Start {
        let (bridge, start) =
            Bridge::start(self.main, &self.options(extra), ask).expect("the brain DLL loads");
        self.bridge = Some(bridge);
        BRIDGE.set(Some(bridge));
        if start == Start::Running {
            // Loading is asynchronous on the brain's side.
            self.wait("ready", |c| {
                c.events.iter().any(|e| matches!(e, Event::Ready))
            });
        } else {
            self.take();
        }
        start
    }

    pub fn send(&mut self, command: Command<'_>) {
        self.b().send(&command);
        self.take();
    }

    /// Queues the answer to the next dialog.
    pub fn on_ask(&mut self, answer: impl FnOnce(&Ask) -> Answer + 'static) {
        DIALOGS.with_borrow_mut(|d| d.push_back(Box::new(answer)));
    }

    /// The dialogs asked so far.
    pub fn asked(&self) -> Vec<Ask> {
        ASKED.with_borrow(Clone::clone)
    }

    pub fn pumps(&self) -> u64 {
        PUMPS.get()
    }

    /// Reads what the brain said.
    pub fn take(&mut self) {
        let Some(bridge) = self.bridge else { return };
        for event in bridge.events() {
            match &event {
                Event::Panel(p) => {
                    self.panel = (**p).clone();
                    self.panels += 1;
                }
                Event::SettingsPage(p) => self.page = (**p).clone(),
                Event::RowLeave { token, .. } if self.auto_leave => {
                    bridge.send(&Command::LeaveDone { token: *token });
                }
                _ => {}
            }
            self.events.push(event);
        }
    }

    /// Runs the message loop until `done` or four seconds pass; a time-out is a failed check.
    pub fn wait(&mut self, what: &str, done: impl Fn(&Ctx) -> bool) {
        if !self.wait_for(Duration::from_secs(6), done) {
            self.check(&format!("timed out waiting for {what}"), false);
        }
    }

    pub fn wait_for(&mut self, limit: Duration, done: impl Fn(&Ctx) -> bool) -> bool {
        let start = Instant::now();
        loop {
            self.take();
            if done(self) {
                return true;
            }
            if start.elapsed() > limit {
                return false;
            }
            run_messages();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Runs the message loop for a while (to show that something does not happen).
    pub fn run_for(&mut self, time: Duration) {
        self.wait_for(time, |_| false);
    }

    /// An event matching `test` has arrived, ever.
    pub fn seen(&self, test: impl Fn(&Event) -> bool) -> bool {
        self.events.iter().any(test)
    }

    pub fn titles(&self) -> Vec<String> {
        self.panel.rows.iter().map(|r| r.title.clone()).collect()
    }

    /// Another scenario on the same data folder, as a second process, while this one keeps pumping. True when it passed.
    pub fn other_process(&mut self, scenario: &str) -> bool {
        let exe = std::env::current_exe().expect("own path");
        let mut child = std::process::Command::new(exe)
            .arg(scenario)
            .arg(&self.root)
            .spawn()
            .expect("the second process starts");
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("the second process can be asked") {
                return status.success();
            }
            if start.elapsed() > Duration::from_secs(20) {
                let _ = child.kill(); // our own child, by its handle
                return false;
            }
            self.run_for(Duration::from_millis(50));
        }
    }

    pub fn log_text(&self) -> String {
        let Ok(dir) = std::fs::read_dir(self.root.join("Logs")) else {
            return String::new();
        };
        dir.flatten()
            .filter_map(|f| std::fs::read_to_string(f.path()).ok())
            .collect()
    }
}

/// For a dialog answer that asks the brain something while the dialog is "open".
pub fn current_bridge() -> Bridge {
    BRIDGE.get().expect("the brain is running")
}

pub fn run_messages() {
    let mut msg = MSG::default();
    // SAFETY: an ordinary message loop on the UI thread.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

fn ask(question: Ask) -> Answer {
    ASKED.with_borrow_mut(|a| a.push(question.clone()));
    let next = DIALOGS.with_borrow_mut(VecDeque::pop_front);
    match next {
        Some(answer) => answer(&question),
        None => Answer::Ok { ok: false },
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(b) = BRIDGE.get() {
        match msg {
            WM_BRIDGE_WAKE => pump(b),
            WM_TIMER if w.0 == BRIDGE_TIMER_ID => pump(b),
            WM_HOTKEY | WM_POWERBROADCAST | WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_SETTINGCHANGE => {
                b.message(hwnd, msg, w, l);
            }
            _ => {}
        }
    }
    // SAFETY: the default handling of a window we made.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

fn pump(b: Bridge) {
    PUMPS.set(PUMPS.get() + 1);
    b.pump();
}

fn windows() -> windows::core::Result<(HWND, HWND)> {
    // SAFETY: standard window creation.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("TaskIsland.Scenarios");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let make = || {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        };
        Ok((make()?, make()?))
    }
}

/// `scenarios <name> <folder>` runs one scenario here; anything else runs each in a process of its own.
pub fn main(scenarios: &[Scenario]) {
    // As the app's manifest: without this Windows reports a smaller, unscaled screen.
    // SAFETY: called once, before any window exists.
    let _ = unsafe {
        windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 2 {
        let (name, run) = scenarios
            .iter()
            .find(|(n, _)| *n == args[0])
            .expect("a scenario with that name");
        let (main, notice) = windows().expect("hidden windows");
        let mut ctx = Ctx {
            root: PathBuf::from(&args[1]),
            main,
            notice,
            bridge: None,
            events: Vec::new(),
            panel: Panel::default(),
            page: ti_bridge::SettingsPage::default(),
            panels: 0,
            auto_leave: true,
            failed: 0,
            passed: 0,
        };
        run(&mut ctx);
        ctx.take();
        println!("     {name}: {} passed, {} failed", ctx.passed, ctx.failed);
        std::process::exit(i32::from(ctx.failed != 0));
    }

    let exe = std::env::current_exe().expect("own path");
    // Some scenarios are second halves, started by their first half.
    let wanted: Vec<&str> = scenarios
        .iter()
        .map(|(n, _)| *n)
        .filter(|n| args.first().map_or(!n.starts_with('_'), |a| a == n))
        .collect();
    let children: Vec<_> = wanted
        .iter()
        .map(|name| {
            let folder = tempfile::tempdir().expect("a temporary folder");
            let child = std::process::Command::new(&exe)
                .arg(name)
                .arg(folder.path())
                // Start with Windows is written to a test key, never the real Run key.
                .env("TASKISLAND_RUNKEY", r"Software\TaskIsland-Test\Scenarios")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("the scenario starts");
            (*name, folder, child)
        })
        .collect();
    let mut failed = Vec::new();
    for (name, folder, child) in children {
        let out = child.wait_with_output().expect("the scenario ends");
        print!("{}", String::from_utf8_lossy(&out.stdout));
        if !out.status.success() {
            eprint!("{}", String::from_utf8_lossy(&out.stderr));
            failed.push(name);
            continue;
        }
        // A scenario named `_<name>_again` is a restart: a new process on the folder the first one left.
        let again = format!("_{name}_again");
        if scenarios.iter().any(|(n, _)| *n == again) {
            let status = std::process::Command::new(&exe)
                .arg(&again)
                .arg(folder.path())
                .env("TASKISLAND_RUNKEY", r"Software\TaskIsland-Test\Scenarios")
                .status()
                .expect("the restart runs");
            if !status.success() {
                failed.push(name);
            }
        }
        drop(folder);
    }
    println!(
        "{} scenarios, {} failed {}",
        wanted.len(),
        failed.len(),
        failed.join(" ")
    );
    std::process::exit(i32::from(!failed.is_empty()));
}
