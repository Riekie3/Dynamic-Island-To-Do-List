//! Where the island's window goes and what kind of window it is (`IslandPositioner.cs`, `WindowStyler.cs`). The brain
//! decides the place with the app's own C# code; nothing is worked out here.

use serde_json::Value;
use ti_win::PixelRect;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW,
};

use super::host::IslandEdge;

/// The brain's answer to the question `place`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The window, in screen pixels.
    pub window: PixelRect,
    /// Pixels per DIP of its monitor.
    pub scale: f64,
    pub edge: IslandEdge,
    pub bottom_anchored: bool,
    /// The middle of the small island inside the window, in DIPs.
    pub compact_centre: f64,
}

impl Placement {
    /// `None` when the displays could not be read (they can be briefly gone while waking).
    pub fn from_reply(reply: &Value) -> Option<Self> {
        if reply["ok"] != true {
            return None;
        }
        let window = &reply["window"];
        let number = |v: &Value| v.as_i64().and_then(|n| i32::try_from(n).ok());
        Some(Self {
            window: PixelRect::new(
                number(&window["left"])?,
                number(&window["top"])?,
                number(&window["width"])?,
                number(&window["height"])?,
            ),
            scale: reply["scale"].as_f64()?,
            edge: match reply["pill"]["edge"].as_str()? {
                "Top" => IslandEdge::Top,
                "Bottom" => IslandEdge::Bottom,
                "Left" => IslandEdge::Left,
                "Right" => IslandEdge::Right,
                _ => IslandEdge::None,
            },
            bottom_anchored: reply["bottom_anchored"].as_bool()?,
            compact_centre: reply["compact_centre"].as_f64()?,
        })
    }
}

fn change_ex_style(hwnd: HWND, add: u32, remove: u32) {
    // SAFETY: reading and writing the extended style of a window of this thread.
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new = (old | add as isize) & !(remove as isize);
        if new != old {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
        }
    }
}

/// Not in Alt+Tab or the taskbar, and never takes the focus.
pub fn apply_island_styles(hwnd: HWND) {
    change_ex_style(
        hwnd,
        WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0,
        WS_EX_APPWINDOW.0,
    );
}

/// On while the panel is closed, off while it is open so that typing works.
pub fn set_no_activate(hwnd: HWND, no_activate: bool) {
    if no_activate {
        change_ex_style(hwnd, WS_EX_NOACTIVATE.0, 0);
    } else {
        change_ex_style(hwnd, 0, WS_EX_NOACTIVATE.0);
    }
}

pub fn reassert_topmost(hwnd: HWND) {
    // SAFETY: only the place in the window order changes.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

pub fn bring_to_foreground(hwnd: HWND) {
    // SAFETY: asks Windows to activate a window of this program.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brains_answer_is_read() {
        let reply = serde_json::json!({
            "ok": true, "scale": 1.5,
            "window": { "left": 771, "top": 0, "width": 678, "height": 96 },
            "bottom_anchored": false, "compact_centre": 226.0,
            "pill": { "edge": "Top" },
        });
        let p = Placement::from_reply(&reply).unwrap();
        assert_eq!(p.window, PixelRect::new(771, 0, 678, 96));
        assert_eq!((p.edge, p.compact_centre), (IslandEdge::Top, 226.0));
        assert_eq!(
            Placement::from_reply(&serde_json::json!({ "ok": false })),
            None
        );
    }
}
