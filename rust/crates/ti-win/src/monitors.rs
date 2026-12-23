//! Monitors: enumeration, work areas and DPI scales, in physical pixels.

use std::mem::size_of;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW, MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IsWindow, MONITORINFOF_PRIMARY};
use windows::core::BOOL;

use crate::PixelRect;

/// One attached monitor.
#[derive(Clone, Debug)]
pub struct MonitorDescriptor {
    /// Stable key: the device name without `\\.\`, or `MONITOR_N`.
    pub key: String,
    pub name: String,
    pub bounds: PixelRect,
    pub work_area: PixelRect,
    pub is_primary: bool,
    pub dpi_scale: f64,
}

/// Enumerates all currently attached display monitors, falling back to the
/// primary work area if `EnumDisplayMonitors` returns no entries.
pub fn enumerate_monitors() -> Vec<MonitorDescriptor> {
    let mut list: Vec<MonitorDescriptor> = Vec::new();
    // SAFETY: `list` lives on this stack for the synchronous duration of
    // `EnumDisplayMonitors`; `monitor_enum_proc` only appends to it.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut list as *mut Vec<MonitorDescriptor> as isize),
        )
    };

    if list.is_empty() {
        let work = rect_from_win32(primary_work_area());
        list.push(MonitorDescriptor {
            key: "PRIMARY".to_owned(),
            name: "Primary Display".to_owned(),
            bounds: work,
            work_area: work,
            is_primary: true,
            dpi_scale: primary_monitor_scale(),
        });
    }

    list
}

/// Normalises a Win32 `MONITORINFOEXW::szDevice` string into the stable monitor
/// key used by `MonitorService.cs` (C#).
pub(crate) fn normalise_device_key(raw_device: &str, one_based_index: usize) -> String {
    let stripped = raw_device.strip_prefix(r"\\.\").unwrap_or(raw_device);
    if stripped.trim().is_empty() {
        format!("MONITOR_{one_based_index}")
    } else {
        stripped.to_owned()
    }
}

fn wide_z_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn rect_from_win32(rc: RECT) -> PixelRect {
    PixelRect::new(rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top)
}

unsafe extern "system" fn monitor_enum_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list_ptr = data.0 as *mut Vec<MonitorDescriptor>;
    if list_ptr.is_null() {
        return BOOL(0);
    }

    let mut ex = MONITORINFOEXW::default();
    ex.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `ex` is a `MONITORINFOEXW` whose leading field is `MONITORINFO`
    // with `cbSize = size_of::<MONITORINFOEXW>()`, which `GetMonitorInfoW`
    // inspects to fill the extended struct.
    let ok = unsafe { GetMonitorInfoW(hmon, &mut ex.monitorInfo as *mut MONITORINFO) }.as_bool();
    if ok {
        // SAFETY: `list_ptr` points to the caller's live `Vec` on the stack of
        // `enumerate_monitors` for the duration of this synchronous callback.
        let list = unsafe { &mut *list_ptr };
        let index = list.len() + 1;
        let raw_device = wide_z_to_string(&ex.szDevice);
        let key = normalise_device_key(&raw_device, index);
        let is_primary = (ex.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let name = if is_primary {
            format!("Display {index} (Primary)")
        } else {
            format!("Display {index}")
        };
        list.push(MonitorDescriptor {
            key,
            name,
            bounds: rect_from_win32(ex.monitorInfo.rcMonitor),
            work_area: rect_from_win32(ex.monitorInfo.rcWork),
            is_primary,
            dpi_scale: monitor_scale(hmon),
        });
    }

    BOOL(1)
}

/// Scale of `monitor` as a factor of 96 DPI (1.25 means 125%).
pub fn monitor_scale(monitor: HMONITOR) -> f64 {
    let mut dpi_x = 0u32;
    let mut dpi_y = 0u32;
    // SAFETY: `dpi_x` and `dpi_y` are valid out pointers for GetDpiForMonitor.
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
        && dpi_x > 0
    {
        return f64::from(dpi_x) / 96.0;
    }
    // SAFETY: reads the process's system DPI.
    let system_dpi = unsafe { GetDpiForSystem() };
    if system_dpi > 0 {
        f64::from(system_dpi) / 96.0
    } else {
        1.0
    }
}

/// Scale of the primary monitor as a factor of 96 DPI.
pub fn primary_monitor_scale() -> f64 {
    // SAFETY: MONITOR_DEFAULTTOPRIMARY always yields a valid primary monitor.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    monitor_scale(monitor)
}

/// The primary monitor's work area in physical pixels (`Win32.PrimaryWorkArea`).
pub fn primary_work_area() -> RECT {
    // SAFETY: `MONITOR_DEFAULTTOPRIMARY` always returns the primary monitor handle.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `info.cbSize` is set and `info` is a valid out pointer.
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info.rcWork
}

/// Returns `(work_area, monitor_bounds, dpi_scale)` for the monitor nearest
/// `anchor`'s centre, matching the monitor lookup of a popup.
pub fn monitor_for_rect(anchor: PixelRect) -> (PixelRect, PixelRect, f64) {
    let center = POINT {
        x: anchor.left + anchor.width / 2,
        y: anchor.top + anchor.height / 2,
    };
    // SAFETY: `MONITOR_DEFAULTTONEAREST` always returns a valid monitor handle.
    let monitor = unsafe { MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `info.cbSize` is initialized and `info` is a valid out pointer.
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let to_rect_int = |r: RECT| PixelRect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
    (
        to_rect_int(info.rcWork),
        to_rect_int(info.rcMonitor),
        monitor_scale(monitor),
    )
}

/// Returns `(work_area, monitor_bounds, dpi_scale)` for the owner's monitor,
/// or the monitor currently holding the pointer, falling back to the primary
/// monitor.
pub fn monitor_for_window_or_cursor(owner: Option<HWND>) -> (PixelRect, PixelRect, f64) {
    let monitor = if let Some(hwnd) = owner
        && !hwnd.0.is_null()
        && unsafe { IsWindow(Some(hwnd)) }.as_bool()
    {
        // SAFETY: `hwnd` is verified live; MONITOR_DEFAULTTONEAREST always succeeds.
        unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
    } else {
        let mut cursor = POINT::default();
        // SAFETY: `cursor` is a valid out pointer; falls back to primary on failure.
        if unsafe { GetCursorPos(&mut cursor) }.is_ok() {
            // SAFETY: MONITOR_DEFAULTTONEAREST always returns a valid monitor.
            unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) }
        } else {
            // SAFETY: MONITOR_DEFAULTTOPRIMARY always returns the primary monitor.
            unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) }
        }
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `info.cbSize` is initialized and `info` is a valid out pointer.
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let to_rect_int = |r: RECT| PixelRect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
    (
        to_rect_int(info.rcWork),
        to_rect_int(info.rcMonitor),
        monitor_scale(monitor),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_key_strips_win32_prefix_and_falls_back() {
        assert_eq!(normalise_device_key(r"\\.\DISPLAY1", 1), "DISPLAY1");
        assert_eq!(normalise_device_key("DISPLAY2", 2), "DISPLAY2");
        assert_eq!(normalise_device_key(r"\\.\   ", 3), "MONITOR_3");
        assert_eq!(normalise_device_key("", 4), "MONITOR_4");
    }

    #[test]
    fn enumerate_monitors_returns_at_least_one_valid_primary_monitor() {
        let monitors = enumerate_monitors();
        assert!(!monitors.is_empty());
        assert!(monitors.iter().any(|m| m.is_primary));
        for monitor in &monitors {
            assert!(!monitor.key.is_empty());
            assert!(!monitor.key.starts_with(r"\\.\"));
            assert!(monitor.bounds.width > 0);
            assert!(monitor.bounds.height > 0);
            assert!(monitor.work_area.width > 0);
            assert!(monitor.work_area.height > 0);
            assert!(monitor.dpi_scale > 0.0);
        }
    }
}
