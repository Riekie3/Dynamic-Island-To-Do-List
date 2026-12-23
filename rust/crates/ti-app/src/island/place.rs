//! Where the island's window goes and what kind of window it is (`IslandPositioner.cs`, `WindowStyler.cs`). The brain
//! decides the place with the app's own C# code; nothing is worked out here.

use serde_json::Value;
use ti_win::PixelRect;
use ti_win::desktop::change_ex_style;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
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
    /// The top left corner of the resting pill on its monitor, in DIPs.
    pub pill: (f64, f64),
    /// The width of that monitor, in DIPs.
    pub monitor_width: f64,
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
            pill: (
                reply["pill"]["left"].as_f64()?,
                reply["pill"]["top"].as_f64()?,
            ),
            monitor_width: reply["monitor"]["width"].as_f64()? / reply["scale"].as_f64()?,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brains_answer_is_read() {
        let reply = serde_json::json!({
            "ok": true, "scale": 1.5,
            "window": { "left": 771, "top": 0, "width": 678, "height": 96 },
            "bottom_anchored": false, "compact_centre": 226.0,
            "monitor": { "left": 0, "top": 0, "width": 2220, "height": 1440 },
            "pill": { "left": 370.0, "top": 0.0, "edge": "Top" },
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
