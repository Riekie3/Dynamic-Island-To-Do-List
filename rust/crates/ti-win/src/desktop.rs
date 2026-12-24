//! Small questions and orders to Windows about windows, the pointer and the user's colours, so that the program itself
//! needs no `unsafe`.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, IsWindowEnabled, VK_LWIN, VK_RWIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GWL_EXSTYLE, GetClientRect, GetCursorPos, GetForegroundWindow,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST,
    IsIconic, IsWindowVisible, MB_ICONERROR, MB_OK, MessageBoxW, SM_CXSCREEN, SM_CYSCREEN,
    SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use crate::PixelRect;

/// A dark title bar (`DWMWA_USE_IMMERSIVE_DARK_MODE`) for a window of this program.
pub fn set_dark_title(hwnd: HWND, dark: bool) {
    let value = BOOL::from(dark);
    // SAFETY: the attribute takes a BOOL that lives for the call.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const value).cast(),
            4,
        )
    };
}

/// Lets a window take input again, or not: a dialog holds its owner.
pub fn set_enabled(hwnd: HWND, on: bool) {
    // SAFETY: only changes the enabled state; an unknown window is ignored.
    let _ = unsafe { EnableWindow(hwnd, on) };
}

/// Locks every window this thread shows except `keep`, as a dialog of WPF does. Returns the windows it locked, for
/// [`set_enabled`] to open again.
pub fn lock_others(keep: HWND) -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, alive for the whole enumeration on this thread.
        let found = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
        found.push(hwnd);
        true.into()
    }
    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: the callback only writes to `found`, which outlives the call.
    let _ = unsafe {
        EnumThreadWindows(
            GetWindowThreadProcessId(keep, None),
            Some(each),
            LPARAM((&raw mut found) as isize),
        )
    };
    // SAFETY: only reads the state of a window.
    found.retain(|&at| unsafe {
        at != keep && IsWindowVisible(at).as_bool() && IsWindowEnabled(at).as_bool()
    });
    for &at in &found {
        set_enabled(at, false);
    }
    found
}

/// Brings a window of this program to the front.
pub fn activate(hwnd: HWND) {
    // SAFETY: Windows refuses when it may not; nothing else happens then.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

/// The outer size that gives this inside size.
fn outer_size(hwnd: HWND, width: i32, height: i32) -> (i32, i32) {
    let (mut whole, mut inside) = (RECT::default(), RECT::default());
    // SAFETY: both are valid out pointers; failures leave zero rectangles.
    unsafe {
        let _ = GetWindowRect(hwnd, &mut whole);
        let _ = GetClientRect(hwnd, &mut inside);
    }
    (
        width + (whole.right - whole.left) - (inside.right - inside.left),
        height + (whole.bottom - whole.top) - (inside.bottom - inside.top),
    )
}

/// Gives a window this inside size where it is.
pub fn resize_client(hwnd: HWND, width: i32, height: i32) {
    let (w, h) = outer_size(hwnd, width, height);
    // SAFETY: moves no other window; an unknown window is ignored.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            w,
            h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// Gives a window this inside size, centred on its owner, or on the primary screen without one.
pub fn fit_client(hwnd: HWND, owner: Option<HWND>, width: i32, height: i32) {
    let (w, h) = outer_size(hwnd, width, height);
    let mut over = RECT::default();
    // SAFETY: valid out pointer; without an owner the screen's size is read.
    unsafe {
        match owner {
            Some(owner) => {
                let _ = GetWindowRect(owner, &mut over);
            }
            None => {
                over.right = GetSystemMetrics(SM_CXSCREEN);
                over.bottom = GetSystemMetrics(SM_CYSCREEN);
            }
        }
    }
    let x = over.left + (over.right - over.left - w) / 2;
    let y = over.top + (over.bottom - over.top - h) / 2;
    // SAFETY: as above.
    let _ = unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
}

/// Where the inside of a window starts, in screen pixels.
pub fn client_origin(hwnd: HWND) -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: `at` is a valid point; an unknown window leaves it at (0, 0).
    let _ = unsafe { ClientToScreen(hwnd, &mut at) };
    (at.x, at.y)
}

/// A minimised window comes back.
pub fn restore(hwnd: HWND) {
    // SAFETY: a window of this program; no pointers.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
}

/// Either Windows key is held.
pub fn windows_key_down() -> bool {
    // SAFETY: reads this thread's keyboard state.
    unsafe { GetKeyState(i32::from(VK_LWIN.0)) < 0 || GetKeyState(i32::from(VK_RWIN.0)) < 0 }
}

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

/// A plain Windows task dialog in the middle of the screen. Returns the button clicked, or `None` for Esc and the ✕.
/// The last button is the default one. It has its own message loop: the caller must hold nothing borrowed.
pub fn task_dialog(
    heading: &str,
    text: &str,
    details: Option<&str>,
    error: bool,
    buttons: &[&str],
) -> Option<usize> {
    use windows::Win32::UI::Controls::{
        TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_ERROR_ICON,
        TD_INFORMATION_ICON, TDF_ALLOW_DIALOG_CANCELLATION, TaskDialogIndirect,
    };
    /// The first of our buttons; the ids below are Windows' own (OK, Cancel, ...).
    const FIRST: i32 = 100;
    let texts: Vec<HSTRING> = buttons.iter().map(|b| HSTRING::from(*b)).collect();
    let listed: Vec<TASKDIALOG_BUTTON> = (FIRST..)
        .zip(&texts)
        .map(|(id, t)| TASKDIALOG_BUTTON {
            nButtonID: id,
            pszButtonText: PCWSTR(t.as_ptr()),
        })
        .collect();
    let plain = format!("{heading}\n\n{text}");
    let title = HSTRING::from("TaskIsland");
    let heading = HSTRING::from(heading);
    let text = HSTRING::from(text);
    let details = HSTRING::from(details.unwrap_or_default());
    let collapsed = HSTRING::from("Details");
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        pszMainInstruction: PCWSTR(heading.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: if error {
                TD_ERROR_ICON
            } else {
                TD_INFORMATION_ICON
            },
        },
        cButtons: listed.len() as u32,
        pButtons: listed.as_ptr(),
        nDefaultButton: FIRST + listed.len() as i32 - 1,
        ..Default::default()
    };
    if !details.is_empty() {
        config.pszExpandedInformation = PCWSTR(details.as_ptr());
        config.pszCollapsedControlText = PCWSTR(collapsed.as_ptr());
    }
    let mut chosen = 0;
    // SAFETY: every string and the buttons live until the call returns.
    if let Err(error) = unsafe { TaskDialogIndirect(&config, Some(&mut chosen), None, None) } {
        // No common controls 6 (a program without the manifest, such as a test): say it plainly.
        error_box("TaskIsland", &format!("{plain}\n\n{error}"));
        return None;
    }
    usize::try_from(chosen - FIRST)
        .ok()
        .filter(|i| *i < listed.len())
}

/// Explorer on a folder of the program's own data, after a click (`App.OpenFolder`).
pub fn open_folder(folder: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    std::fs::create_dir_all(folder)?;
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    std::process::Command::new(std::path::Path::new(&windows).join("explorer.exe"))
        .raw_arg(format!("\"{}\"", folder.display()))
        .spawn()
        .map(drop)
}

/// Asks Windows to tell `hwnd` about lock, unlock and remote sessions (`WM_WTSSESSION_CHANGE`). Ends with the window.
pub fn session_notices(hwnd: HWND) -> bool {
    use windows::Win32::System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
    };
    // SAFETY: our own window.
    unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }.is_ok()
}
