//! A window without a picture that runs through one scenario and checks each answer. Run it with run.ps1.

mod bridge;

use std::cell::{Cell, RefCell};
use std::time::Instant;

use bridge::{Bridge, TIMER_ID, WM_WAKE, take_events};
use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const SCRIPT_TIMER: usize = 2;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;

thread_local! {
    static BRIDGE: Cell<Option<Bridge>> = const { Cell::new(None) };
    static PANEL: RefCell<Value> = const { RefCell::new(Value::Null) };
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static STEP: Cell<usize> = const { Cell::new(0) };
    static PUMPED_IN_DIALOG: Cell<u32> = const { Cell::new(0) };
    static IN_DIALOG: Cell<bool> = const { Cell::new(false) };
    static FAILED: Cell<u32> = const { Cell::new(0) };
}

fn handle_events() {
    for e in take_events() {
        match e["ev"].as_str().unwrap_or("") {
            "panel" => PANEL.set(e),
            // A real view plays the animation first. Here the row is gone at once.
            "row_leave" => {
                SEEN.with_borrow_mut(|s| s.push(format!("row_leave {}", e["kind"].as_str().unwrap_or(""))));
                if let Some(b) = BRIDGE.get() {
                    b.call(&json!({"cmd": "leave_done", "token": e["token"]}));
                }
            }
            _ => SEEN.with_borrow_mut(|s| s.push(e.to_string())),
        }
    }
}

/// Stands in for the real dialogs: runs a message loop like a modal window, until the brain was pumped once, and answers.
fn ask(q: &Value) -> Value {
    IN_DIALOG.set(true);
    let start = Instant::now();
    let mut msg = MSG::default();
    while PUMPED_IN_DIALOG.get() == 0 && start.elapsed().as_millis() < 4000 {
        // SAFETY: an ordinary message loop on the UI thread.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    IN_DIALOG.set(false);
    let kind = q["ask"].as_str().unwrap_or("");
    SEEN.with_borrow_mut(|s| s.push(format!("ask {kind}")));
    match kind {
        "save_file" => json!({"path": std::env::args().nth(1).unwrap_or_default() + r"\export.json"}),
        "edit_list" => {
            let b = BRIDGE.get();
            let taken = b.and_then(|b| b.query(&json!({"q": "list_name", "name": "Personal"})));
            check("name check while the dialog is open", taken.is_some_and(|v| v["error"].is_string()));
            json!({"ok": true, "name": "Garden", "color": "#34C759"})
        }
        "choose" => json!({"index": 0}),
        _ => json!({"ok": false}),
    }
}

fn check(what: &str, ok: bool) {
    println!("{} {what}", if ok { "ok  " } else { "FAIL" });
    if !ok {
        FAILED.set(FAILED.get() + 1);
    }
}

fn titles() -> Vec<String> {
    PANEL.with_borrow(|p| {
        p["rows"].as_array().map(|r| r.iter().map(|x| x["title"].as_str().unwrap_or("").to_owned()).collect()).unwrap_or_default()
    })
}

fn first_id() -> i64 {
    PANEL.with_borrow(|p| p["rows"][0]["id"].as_i64().unwrap_or(0))
}

fn seen(text: &str) -> bool {
    SEEN.with_borrow(|s| s.iter().any(|x| x.contains(text)))
}

fn step(hwnd: HWND, b: Bridge) {
    let n = STEP.replace(STEP.get() + 1);
    let command = match n {
        0 => {
            check("started", seen("\"ready\""));
            check("nothing went wrong at start", !seen("\"error\"") && !seen("start_failed"));
            check("version is the program's", b.query(&json!({"q": "version"})).is_some_and(|v| v.to_string().contains("2.0.0")));
            b.call(&json!({"cmd": "add", "text": "Water the plants"}));
            json!({"cmd": "add", "text": "Buy café beans 买 tomorrow 9am"})
        }
        1 => {
            check("typed date understood, letters kept", titles().iter().any(|t| t == "Buy café beans 买"));
            json!({"cmd": "tick", "id": first_id(), "on": true})
        }
        2 => {
            check("a ticked row stays for a moment", PANEL.with_borrow(|p| p["rows"][0]["done"] == true));
            return;
        }
        // Steps are 600 ms apart: the 2 s wait of a ticked row ends in between, through the brain's own timer.
        3..=5 => return,
        6 => {
            check("then it slides out", seen("row_leave SlideOut") && PANEL.with_borrow(|p| p["rows"][0]["done"] == false));
            json!({"cmd": "delete", "id": first_id()})
        }
        7 => {
            check("delete asks for its animation", seen("row_leave Delete"));
            json!({"cmd": "undo"})
        }
        // Its 2 s wait ends while the "Save as" dialog is open.
        8 => {
            check("undo brings it back", titles().len() == 1);
            b.call(&json!({"cmd": "tick", "id": first_id(), "on": true}));
            json!({"cmd": "export"})
        }
        9 => {
            let file = std::env::args().nth(1).unwrap_or_default() + r"\export.json";
            check("export wrote its file", std::fs::read_to_string(file).is_ok_and(|t| t.contains("caf")));
            check("timers and messages ran while a dialog was open", PUMPED_IN_DIALOG.get() > 0);
            json!({"cmd": "new_list"})
        }
        10 => {
            check("new list asked by dialog", seen("ask edit_list"));
            b.message(hwnd, WM_WTSSESSION_CHANGE, WPARAM(7), LPARAM(0)); // lock
            return;
        }
        11 => {
            check("lock closes the panel", seen("collapse"));
            b.message(hwnd, WM_WTSSESSION_CHANGE, WPARAM(8), LPARAM(0)); // unlock
            return;
        }
        12 => return,
        13 => {
            check("unlock runs the recovery", seen("auto_show"));
            let t = Instant::now();
            for _ in 0..20 {
                b.call(&json!({"cmd": "add", "text": "Speed test"}));
                b.pump();
            }
            println!("     add + new panel picture: {:.1} ms each", t.elapsed().as_secs_f64() * 50.0);
            return;
        }
        14 => {
            check("unknown command does not end the program", {
                b.call(&json!({"cmd": "nonsense"}));
                handle_events();
                seen("Unknown command")
            });
            println!("RESULT failed={}", FAILED.get());
            return;
        }
        15..=19 => return, // time for run.ps1 to read the memory
        _ => {
            // SAFETY: ends the message loop of this thread.
            unsafe { PostQuitMessage(FAILED.get() as i32) };
            return;
        }
    };
    b.call(&command);
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(b) = BRIDGE.get() {
        match msg {
            WM_WAKE => pump(b),
            WM_TIMER if w.0 == TIMER_ID => pump(b),
            WM_TIMER if w.0 == SCRIPT_TIMER && !IN_DIALOG.get() => step(hwnd, b),
            WM_HOTKEY | WM_POWERBROADCAST | WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_SETTINGCHANGE => {
                b.message(hwnd, msg, w, l);
            }
            _ => {}
        }
        handle_events();
    }
    // SAFETY: the default handling of a window we made.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

fn pump(b: Bridge) {
    if IN_DIALOG.get() {
        PUMPED_IN_DIALOG.set(PUMPED_IN_DIALOG.get() + 1);
    }
    b.pump();
}

fn main() -> windows::core::Result<()> {
    let root = std::env::args().nth(1).expect("usage: bridge-example <empty test folder>");
    // SAFETY: standard window creation and message loop.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("TaskIsland.BridgeExample");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance.into(), lpszClassName: class, ..Default::default() });
        let make = || CreateWindowExW(WS_EX_TOOLWINDOW, class, PCWSTR::null(), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance.into()), None);
        let (main, notice) = (make()?, make()?);
        let t = Instant::now();
        let options = json!({"root": root, "version": "2.0.0", "full_motion": true, "hwnd": main.0 as isize, "notice_hwnd": notice.0 as isize});
        BRIDGE.set(Some(Bridge::start(main, &options, ask)?));
        handle_events();
        println!("     load, open database, first panel: {:?}", t.elapsed());
        SetTimer(Some(main), SCRIPT_TIMER, 600, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
        std::process::exit(msg.wParam.0 as i32)
    }
}
