//! Loading the DLL and passing JSON both ways. Everything here runs on the UI thread, except `wake`.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::Win32::Foundation::{E_FAIL, HMODULE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    LoadLibraryExW,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP};
use windows::core::{PCSTR, Result, s, w};

use crate::{Answer, Ask, Command, Event, Question};

/// Posted to the window given to [`Bridge::start`]: call [`Bridge::pump`].
pub const WM_BRIDGE_WAKE: u32 = WM_APP + 0x100;
/// The timer id on that window: call [`Bridge::pump`] when it fires.
pub const BRIDGE_TIMER_ID: usize = 0x5449_0001;

/// Answers a dialog question. It may run a message loop, so [`Bridge::pump`] can be called again from inside.
pub type AskHandler = fn(Ask) -> Answer;

/// Same order as `HostTable` in Host.cs.
#[repr(C)]
struct HostTable {
    event: extern "C" fn(*const u8, i32),
    wake: extern "C" fn(),
    set_timer: extern "C" fn(i32),
    ask: extern "C" fn(*const u8, i32, *mut u8, i32) -> i32,
}

type Init = unsafe extern "C" fn(*const HostTable, *const u8, i32) -> i32;
/// The brain has been shut down: nothing goes to it any more.
static CLOSED: AtomicBool = AtomicBool::new(false);

type Call = unsafe extern "C" fn(*const u8, i32);
type Query = unsafe extern "C" fn(*const u8, i32, *mut u8, i32) -> i32;
type Pump = unsafe extern "C" fn();
type Message = unsafe extern "C" fn(isize, i32, isize, isize) -> i32;
type Shutdown = unsafe extern "C" fn(i32);

static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// A wake message is on its way: no second one is posted until the brain is pumped.
static WAKE_POSTED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static EVENTS: RefCell<VecDeque<Vec<u8>>> = const { RefCell::new(VecDeque::new()) };
    static ASK: Cell<Option<AskHandler>> = const { Cell::new(None) };
    static UNREADABLE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// How the start went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Running,
    /// The brain could not start, or the user chose Exit.
    Failed,
    /// Another TaskIsland was asked to open: exit now.
    AlreadyRunning,
}

/// Plain function pointers, so it can be copied out of any borrow before a call.
#[derive(Clone, Copy)]
pub struct Bridge {
    call: Call,
    shutdown: Shutdown,
    query: Query,
    pump: Pump,
    message: Message,
}

fn window() -> HWND {
    HWND(WINDOW.load(Ordering::Relaxed) as *mut c_void)
}

/// # Safety
/// `p` and `n` must describe readable memory that stays alive during the call.
unsafe fn bytes<'a>(p: *const u8, n: i32) -> &'a [u8] {
    // SAFETY: promised by the caller.
    unsafe { std::slice::from_raw_parts(p, usize::try_from(n).unwrap_or(0)) }
}

extern "C" fn on_event(p: *const u8, n: i32) {
    // SAFETY: the brain passes a pinned buffer of n bytes.
    let event = unsafe { bytes(p, n) }.to_vec();
    EVENTS.with_borrow_mut(|q| q.push_back(event));
}

extern "C" fn on_wake() {
    if WAKE_POSTED.swap(true, Ordering::SeqCst) {
        return;
    }
    // SAFETY: posting to a window is allowed from any thread.
    if unsafe { PostMessageW(Some(window()), WM_BRIDGE_WAKE, WPARAM(0), LPARAM(0)) }.is_err() {
        WAKE_POSTED.store(false, Ordering::SeqCst); // the window is gone, or its queue is full: try again next time
    }
}

extern "C" fn on_set_timer(ms: i32) {
    // SAFETY: called on the thread that owns the window.
    unsafe {
        match u32::try_from(ms) {
            Ok(ms) => {
                SetTimer(Some(window()), BRIDGE_TIMER_ID, ms, None);
            }
            Err(_) => {
                let _ = KillTimer(Some(window()), BRIDGE_TIMER_ID);
            }
        }
    }
}

extern "C" fn on_ask(p: *const u8, n: i32, answer: *mut u8, size: i32) -> i32 {
    // SAFETY: as in on_event.
    let question = unsafe { bytes(p, n) };
    let Some(handler) = ASK.get() else { return -1 };
    let question = match serde_json::from_slice::<Ask>(question) {
        Ok(q) => q,
        Err(e) => {
            unreadable("question", question, &e);
            return -1;
        }
    };
    let Ok(text) = serde_json::to_vec(&handler(question)) else {
        return -1;
    };
    if text.len() > usize::try_from(size).unwrap_or(0) {
        return -1;
    }
    // SAFETY: the brain gives a buffer of `size` bytes and the text fits.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), answer, text.len()) };
    i32::try_from(text.len()).unwrap_or(-1)
}

fn unreadable(what: &str, text: &[u8], error: &serde_json::Error) {
    let start: String = String::from_utf8_lossy(text).chars().take(200).collect();
    UNREADABLE.with_borrow_mut(|u| {
        u.push(format!(
            "unreadable {what} from the brain ({error}): {start}"
        ))
    });
}

impl Bridge {
    /// Loads the DLL beside the program and starts the brain. `hwnd` gets the wake messages and the timer. `options` is
    /// the JSON of `ti_init` (guide step R1.2).
    pub fn start(
        hwnd: HWND,
        options: &serde_json::Value,
        ask: AskHandler,
    ) -> Result<(Self, Start)> {
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        ASK.set(Some(ask));
        // SAFETY: the DLL lies beside the program; the types match the exports in Exports.cs.
        unsafe {
            let dll = LoadLibraryExW(
                w!("TaskIsland.Brain.dll"),
                None,
                LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .map_err(|error| {
                windows::core::Error::new(
                    error.code(),
                    format!(
                        "A part of the program is missing or damaged: TaskIsland.Brain.dll, which belongs in the same \
                         folder as TaskIsland. Install TaskIsland again.\n\n{}",
                        error.message()
                    ),
                )
            })?;
            let init: Init =
                std::mem::transmute::<*const c_void, Init>(address(dll, s!("ti_init"))?);
            let bridge = Self {
                call: std::mem::transmute::<*const c_void, Call>(address(dll, s!("ti_call"))?),
                query: std::mem::transmute::<*const c_void, Query>(address(dll, s!("ti_query"))?),
                pump: std::mem::transmute::<*const c_void, Pump>(address(dll, s!("ti_pump"))?),
                message: std::mem::transmute::<*const c_void, Message>(address(
                    dll,
                    s!("ti_message"),
                )?),
                shutdown: std::mem::transmute::<*const c_void, Shutdown>(address(
                    dll,
                    s!("ti_shutdown"),
                )?),
            };
            let table = HostTable {
                event: on_event,
                wake: on_wake,
                set_timer: on_set_timer,
                ask: on_ask,
            };
            let text = options.to_string();
            let start = match init(&table, text.as_ptr(), length(&text)?) {
                0 => Start::Running,
                2 => Start::AlreadyRunning,
                _ => Start::Failed,
            };
            Ok((bridge, start))
        }
    }

    pub fn send(self, command: &Command<'_>) {
        if let Ok(text) = serde_json::to_string(command) {
            self.send_text(&text);
        }
    }

    /// `ti_shutdown`: the brain saves what is open, stops its timers, closes the database and releases the lock.
    /// After it nothing is called any more (a later send or pump does nothing), and the DLL stays loaded.
    pub fn shutdown(self, code: i32) {
        if !CLOSED.swap(true, Ordering::SeqCst) {
            // SAFETY: a plain number; UI thread.
            unsafe { (self.shutdown)(code) }
        }
    }

    /// [`Bridge::send`] with the JSON already written (scenarios send wrong texts on purpose).
    pub fn send_text(self, text: &str) {
        let Ok(length) = length(text) else { return };
        if CLOSED.load(Ordering::SeqCst) {
            return;
        }
        // SAFETY: the text lives until the call returns.
        unsafe { (self.call)(text.as_ptr(), length) }
    }

    pub fn query(self, question: &Question<'_>) -> Option<serde_json::Value> {
        if CLOSED.load(Ordering::SeqCst) {
            return None;
        }
        let text = serde_json::to_string(question).ok()?;
        let mut answer = vec![0u8; 64 * 1024];
        // SAFETY: both buffers live until the call returns.
        let n = unsafe {
            (self.query)(
                text.as_ptr(),
                length(&text).ok()?,
                answer.as_mut_ptr(),
                i32::try_from(answer.len()).ok()?,
            )
        };
        serde_json::from_slice(answer.get(..usize::try_from(n).ok()?)?).ok()
    }

    /// Runs what the brain has waiting and the timers that are due.
    pub fn pump(self) {
        WAKE_POSTED.store(false, Ordering::SeqCst); // before the call: work that arrives during it posts again
        if !CLOSED.load(Ordering::SeqCst) {
            // SAFETY: no arguments; UI thread.
            unsafe { (self.pump)() }
        }
    }

    /// Hands a window message to the brain's hooks. True when one of them used it.
    pub fn message(self, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        if CLOSED.load(Ordering::SeqCst) {
            return false;
        }
        // SAFETY: plain numbers; UI thread.
        unsafe { (self.message)(hwnd.0 as isize, msg.cast_signed(), w.0.cast_signed(), l.0) != 0 }
    }

    /// The events since the last call, in the order they were sent. An unreadable one is logged and skipped.
    pub fn events(self) -> Vec<Event> {
        let raw: Vec<Vec<u8>> = EVENTS.with_borrow_mut(|q| q.drain(..).collect());
        let events = raw
            .iter()
            .filter_map(|text| {
                serde_json::from_slice(text)
                    .map_err(|e| unreadable("event", text, &e))
                    .ok()
            })
            .collect();
        for text in UNREADABLE.with_borrow_mut(std::mem::take) {
            self.send(&Command::Log { text: &text });
        }
        events
    }
}

fn length(text: &str) -> Result<i32> {
    i32::try_from(text.len()).map_err(|_| windows::core::Error::from_hresult(E_FAIL))
}

/// # Safety
/// `dll` must be a loaded module.
unsafe fn address(dll: HMODULE, name: PCSTR) -> Result<*const c_void> {
    // SAFETY: promised by the caller.
    let found = unsafe { GetProcAddress(dll, name) };
    found
        .map(|f| f as *const c_void)
        .ok_or_else(windows::core::Error::from_thread)
}
