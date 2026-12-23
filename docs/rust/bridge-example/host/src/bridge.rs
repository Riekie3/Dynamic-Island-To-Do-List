//! The Rust half of the bridge: loads TaskIsland.Brain.dll and passes JSON both ways.
//! Everything here runs on the UI thread, except `wake`.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};

use serde_json::Value;
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP};
use windows::core::{PCSTR, s, w};

pub const WM_WAKE: u32 = WM_APP + 1;
pub const TIMER_ID: usize = 1;

/// Same order as `HostTable` in Host.cs.
#[repr(C)]
struct HostTable {
    event: extern "C" fn(*const u8, i32),
    wake: extern "C" fn(),
    set_timer: extern "C" fn(i32),
    ask: extern "C" fn(*const u8, i32, *mut u8, i32) -> i32,
}

type Init = unsafe extern "C" fn(*const HostTable, *const u8, i32) -> i32;
type Call = unsafe extern "C" fn(*const u8, i32);
type Query = unsafe extern "C" fn(*const u8, i32, *mut u8, i32) -> i32;
type Pump = unsafe extern "C" fn();
type Message = unsafe extern "C" fn(isize, i32, isize, isize) -> i32;

/// The answer to a dialog question. It may run a message loop, so `pump` can be called again from inside.
pub type AskHandler = fn(&Value) -> Value;

static WINDOW: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static EVENTS: RefCell<VecDeque<Value>> = const { RefCell::new(VecDeque::new()) };
    static ASK: Cell<Option<AskHandler>> = const { Cell::new(None) };
}

/// Plain function pointers, so it can be copied out of any borrow before a call. Never call it while something is borrowed.
#[derive(Clone, Copy)]
pub struct Bridge {
    call: Call,
    query: Query,
    pump: Pump,
    message: Message,
}

fn window() -> HWND {
    HWND(WINDOW.load(Ordering::Relaxed) as *mut c_void)
}

/// # Safety
/// `p` and `n` must describe readable memory. The brain keeps it alive during the call.
unsafe fn parse(p: *const u8, n: i32) -> Value {
    // SAFETY: promised by the caller.
    let bytes = unsafe { std::slice::from_raw_parts(p, n as usize) };
    serde_json::from_slice(bytes).unwrap_or(Value::Null)
}

extern "C" fn on_event(p: *const u8, n: i32) {
    // SAFETY: the brain passes a pinned buffer of n bytes.
    let event = unsafe { parse(p, n) };
    EVENTS.with_borrow_mut(|q| q.push_back(event));
}

extern "C" fn on_wake() {
    // SAFETY: posting to a window is allowed from any thread; a failure only means the window is already gone.
    let _ = unsafe { PostMessageW(Some(window()), WM_WAKE, WPARAM(0), LPARAM(0)) };
}

extern "C" fn on_set_timer(ms: i32) {
    // SAFETY: called on the thread that owns the window.
    unsafe {
        if ms < 0 {
            let _ = KillTimer(Some(window()), TIMER_ID);
        } else {
            SetTimer(Some(window()), TIMER_ID, ms as u32, None);
        }
    }
}

extern "C" fn on_ask(p: *const u8, n: i32, answer: *mut u8, size: i32) -> i32 {
    // SAFETY: as in on_event.
    let question = unsafe { parse(p, n) };
    let Some(handler) = ASK.get() else { return -1 };
    let text = handler(&question).to_string();
    if text.len() > size as usize {
        return -1;
    }
    // SAFETY: the brain gives a buffer of `size` bytes and the text fits.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), answer, text.len()) };
    text.len() as i32
}

impl Bridge {
    pub fn start(hwnd: HWND, options: &Value, ask: AskHandler) -> windows::core::Result<Self> {
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        ASK.set(Some(ask));
        // SAFETY: the DLL lies beside the program; the types match the exports in Exports.cs.
        unsafe {
            let dll = LoadLibraryExW(
                w!("TaskIsland.Brain.dll"),
                None,
                LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )?;
            let init: Init = std::mem::transmute(address(dll, s!("ti_init"))?);
            let bridge = Self {
                call: std::mem::transmute::<*const c_void, Call>(address(dll, s!("ti_call"))?),
                query: std::mem::transmute::<*const c_void, Query>(address(dll, s!("ti_query"))?),
                pump: std::mem::transmute::<*const c_void, Pump>(address(dll, s!("ti_pump"))?),
                message: std::mem::transmute::<*const c_void, Message>(address(dll, s!("ti_message"))?),
            };
            let table = HostTable { event: on_event, wake: on_wake, set_timer: on_set_timer, ask: on_ask };
            let text = options.to_string();
            if init(&table, text.as_ptr(), text.len() as i32) != 0 {
                return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL));
            }
            Ok(bridge)
        }
    }

    pub fn call(self, command: &Value) {
        let text = command.to_string();
        // SAFETY: the text lives until the call returns.
        unsafe { (self.call)(text.as_ptr(), text.len() as i32) }
    }

    pub fn query(self, question: &Value) -> Option<Value> {
        let text = question.to_string();
        let mut answer = vec![0u8; 64 * 1024];
        // SAFETY: both buffers live until the call returns.
        let n = unsafe { (self.query)(text.as_ptr(), text.len() as i32, answer.as_mut_ptr(), answer.len() as i32) };
        serde_json::from_slice(answer.get(..usize::try_from(n).ok()?)?).ok()
    }

    pub fn pump(self) {
        // SAFETY: no arguments; UI thread.
        unsafe { (self.pump)() }
    }

    pub fn message(self, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        // SAFETY: plain numbers; UI thread.
        unsafe { (self.message)(hwnd.0 as isize, msg as i32, w.0 as isize, l.0) != 0 }
    }
}

/// Events in the order they were sent. Handle them after the call into the brain has returned.
pub fn take_events() -> Vec<Value> {
    EVENTS.with_borrow_mut(|q| q.drain(..).collect())
}

/// # Safety
/// `dll` must be a loaded module.
unsafe fn address(dll: HMODULE, name: PCSTR) -> windows::core::Result<*const c_void> {
    // SAFETY: promised by the caller.
    let found = unsafe { GetProcAddress(dll, name) };
    found.map(|f| f as *const c_void).ok_or_else(windows::core::Error::from_thread)
}
