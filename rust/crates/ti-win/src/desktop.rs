//! Small questions and orders to Windows about windows, the pointer and the user's colours, so that the program itself
//! needs no `unsafe`.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST,
    MB_ICONERROR, MB_OK, MessageBoxW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::PixelRect;

/// Where the mouse pointer is, in screen pixels.
pub fn pointer() -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: `at` is a valid out pointer; it stays (0, 0) when Windows refuses.
    let _ = unsafe { GetCursorPos(&mut at) };
    (at.x, at.y)
}

/// The window that has the keyboard, of any program.
pub fn foreground() -> HWND {
    // SAFETY: no arguments; only a handle comes back.
    unsafe { GetForegroundWindow() }
}

pub fn window_rect(hwnd: HWND) -> PixelRect {
    let mut at = RECT::default();
    // SAFETY: `at` is a valid out pointer; an unknown window leaves it empty.
    let _ = unsafe { GetWindowRect(hwnd, &mut at) };
    PixelRect::new(at.left, at.top, at.right - at.left, at.bottom - at.top)
}

/// Adds and removes extended styles (`WS_EX_...`) of a window of this program.
pub fn change_ex_style(hwnd: HWND, add: u32, remove: u32) {
    // SAFETY: reading and writing the extended style; no pointers.
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new = (old | add as isize) & !(remove as isize);
        if new != old {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
        }
    }
}

/// Puts the window above the others again, without giving it the keyboard.
pub fn reassert_topmost(hwnd: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: only the place in the window order changes.
    let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
}

pub fn bring_to_foreground(hwnd: HWND) {
    // SAFETY: asks Windows to activate a window of this program.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

/// A plain message box with an error sign.
pub fn error_box(title: &str, text: &str) {
    // SAFETY: both strings live for the call.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// The user's Windows accent colour as red, green and blue (`Appearance.WindowsAccent`).
pub fn windows_accent() -> Option<[u8; 3]> {
    let read = |name: PCWSTR| {
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: `value` has room for the four bytes asked for.
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\DWM"),
                name,
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&raw mut size),
            )
        };
        result.is_ok().then_some(value.to_le_bytes())
    };
    if let Some([r, g, b, _]) = read(w!("AccentColor")) {
        return Some([r, g, b]);
    }
    read(w!("ColorizationColor")).map(|[b, g, r, _]| [r, g, b])
}

/// Whether the taskbar is light (the Windows "system" theme).
pub fn taskbar_is_light() -> bool {
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: `value` has room for the four bytes asked for.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    result.is_ok() && value != 0
}

/// The message Windows uses for `name` (`TaskbarCreated`, when Explorer starts again).
pub fn registered_message(name: windows::core::PCWSTR) -> u32 {
    // SAFETY: a null-terminated string of the caller.
    unsafe { windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(name) }
}
