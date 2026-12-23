//! System notification area (tray) icon backed by `Shell_NotifyIconW`, its notifications and its menu. The app draws
//! the icon and passes the pixels.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HGDIOBJ};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NONE, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    HICON, ICONINFO, MF_GRAYED, MF_SEPARATOR, MF_STRING, PostMessageW, SM_CXSMICON,
    SetForegroundWindow, SetMenuDefaultItem, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL, WM_USER,
};
use windows::core::{Error, PCWSTR, Result};

/// Callback message sent to the tray owner window.
pub const WM_TRAY_CALLBACK: u32 = WM_USER + 100;
/// The notification was clicked (`NIN_BALLOONUSERCLICK`), in the callback's `lparam`.
pub const BALLOON_CLICKED: u32 = WM_USER + 5;

/// Returns the tray small-icon pixel dimension for the current system DPI
/// (16 px at 100%, 20 px at 125%, 24 px at 150%).
pub fn tray_icon_size_px() -> u32 {
    // SAFETY: read-only system DPI and metric queries.
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    // SAFETY: `SM_CXSMICON` is a valid system metric index.
    let raw = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    raw.max(16) as u32
}

/// Builds a Win32 `HICON` from a top-down straight-BGRA `size × size` pixel
/// buffer (`CreateIconIndirect`). Caller owns the returned `HICON` and must
/// release it via `DestroyIcon`.
pub fn create_hicon_from_bgra(pixels: &[u8], size: u32) -> Result<HICON> {
    let expected = (size * size * 4) as usize;
    if size == 0 || pixels.len() < expected {
        return Err(Error::new(E_FAIL, "BGRA icon buffer too small"));
    }
    // SAFETY: `pixels` holds at least `size * size * 4` bytes.
    let hbm_color = unsafe {
        CreateBitmap(
            size as i32,
            size as i32,
            1,
            32,
            Some(pixels.as_ptr() as *const c_void),
        )
    };
    if hbm_color.is_invalid() {
        return Err(Error::from_thread());
    }
    // SAFETY: creates a 1-bpp monochrome mask bitmap of the same dimensions.
    let hbm_mask = unsafe { CreateBitmap(size as i32, size as i32, 1, 1, None) };
    if hbm_mask.is_invalid() {
        // SAFETY: `hbm_color` is owned by this function and unused.
        let _ = unsafe { DeleteObject(HGDIOBJ(hbm_color.0)) };
        return Err(Error::from_thread());
    }

    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    // SAFETY: `info` points to valid temporary GDI bitmaps that `CreateIconIndirect` copies.
    let icon = unsafe { CreateIconIndirect(&info) };
    // SAFETY: `CreateIconIndirect` copied both bitmaps; free our temporary GDI handles.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(hbm_color.0));
        let _ = DeleteObject(HGDIOBJ(hbm_mask.0));
    }
    icon
}

/// Current screen cursor coordinates in physical pixels (for placing the tray menu).
pub fn cursor_screen_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    // SAFETY: `pt` is a valid stack out buffer.
    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
        (pt.x, pt.y)
    } else {
        (0, 0)
    }
}

/// Brings `hwnd` to the foreground before opening a tray context menu so
/// clicking outside dismisses the menu cleanly.
pub fn set_foreground(hwnd: HWND) {
    // SAFETY: standard Win32 foreground call for our own message window.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

fn fill<const N: usize>(buf: &mut [u16; N], text: &str) {
    buf.fill(0);
    for (slot, unit) in buf.iter_mut().take(N - 1).zip(text.encode_utf16()) {
        *slot = unit;
    }
}

/// Owned system tray notification icon. Removes the icon and frees its `HICON`
/// automatically on drop.
pub struct TrayIcon {
    hwnd: HWND,
    id: u32,
    hicon: HICON,
    tip: String,
    added: bool,
}

impl TrayIcon {
    /// Puts an icon owned by `hwnd` in the tray: `pixels` are straight BGRA, `size` x `size`.
    pub fn new(hwnd: HWND, id: u32, pixels: &[u8], size: u32, tip: &str) -> Result<Self> {
        let mut tray = Self {
            hwnd,
            id,
            hicon: create_hicon_from_bgra(pixels, size)?,
            tip: tip.to_owned(),
            added: false,
        };
        tray.add_icon();
        Ok(tray)
    }

    pub fn set_image(&mut self, pixels: &[u8], size: u32) {
        let Ok(next) = create_hicon_from_bgra(pixels, size) else {
            return;
        };
        let old = std::mem::replace(&mut self.hicon, next);
        let mut nid = self.base_nid();
        nid.uFlags = NIF_ICON;
        nid.hIcon = self.hicon;
        // SAFETY: updates our registered tray icon; the old handle is no longer used after it.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            if !old.is_invalid() {
                let _ = DestroyIcon(old);
            }
        }
    }

    pub fn set_tip(&mut self, tip: &str) {
        if self.tip == tip {
            return;
        }
        self.tip = tip.to_owned();
        let mut nid = self.base_nid();
        nid.uFlags = NIF_TIP;
        fill(&mut nid.szTip, &self.tip);
        // SAFETY: updates our registered tray icon's text.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    /// A notification from the tray icon.
    pub fn balloon(&self, title: &str, text: &str) {
        let mut nid = self.base_nid();
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_NONE;
        fill(&mut nid.szInfoTitle, title);
        fill(&mut nid.szInfo, text);
        // SAFETY: shows a notification for our icon.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    /// Adds the icon again: a new Explorer has forgotten every icon.
    pub fn recreate(&mut self) {
        self.remove_icon();
        self.add_icon();
    }

    /// Whether the shell took it.
    pub fn added(&self) -> bool {
        self.added
    }

    fn base_nid(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            ..Default::default()
        }
    }

    fn add_icon(&mut self) {
        let mut nid = self.base_nid();
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = self.hicon;
        fill(&mut nid.szTip, &self.tip);
        // SAFETY: adds our notification icon to the shell tray.
        self.added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
    }

    fn remove_icon(&mut self) {
        if !self.added {
            return;
        }
        let nid = self.base_nid();
        // SAFETY: removes our notification icon from the shell tray.
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
        self.added = false;
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove_icon();
        if !self.hicon.is_invalid() {
            // SAFETY: destroys the icon handle owned by this `TrayIcon`.
            let _ = unsafe { DestroyIcon(self.hicon) };
            self.hicon = HICON::default();
        }
    }
}

/// A line of the tray menu.
pub enum MenuLine {
    Item {
        id: u32,
        text: String,
        enabled: bool,
        /// Shown in bold: what a double-click does.
        default: bool,
    },
    Separator,
}

/// Shows the tray menu at the pointer and waits for the choice. It has its own message loop: the caller must hold
/// nothing borrowed. `owner` is a window of this thread.
pub fn show_menu(owner: HWND, lines: &[MenuLine]) -> Option<u32> {
    let (x, y) = cursor_screen_pos();
    // SAFETY: a menu made, shown and destroyed here; AppendMenuW copies the texts.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for line in lines {
            match line {
                MenuLine::Item {
                    id,
                    text,
                    enabled,
                    default,
                } => {
                    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
                    let flags = if *enabled {
                        MF_STRING
                    } else {
                        MF_STRING | MF_GRAYED
                    };
                    let _ = AppendMenuW(menu, flags, *id as usize, PCWSTR(wide.as_ptr()));
                    if *default {
                        let _ = SetMenuDefaultItem(menu, *id, 0);
                    }
                }
                MenuLine::Separator => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
            }
        }
        // The owner must be in front, or a click elsewhere does not close the menu.
        set_foreground(owner);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        let chosen = TrackPopupMenu(menu, flags, x, y, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        u32::try_from(chosen.0).ok().filter(|id| *id != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_made_from_pixels_and_destroyed() {
        let pixels = vec![0xFF; 16 * 16 * 4];
        let icon = create_hicon_from_bgra(&pixels, 16).unwrap();
        assert!(!icon.is_invalid());
        // SAFETY: destroys the test icon handle.
        unsafe { DestroyIcon(icon) }.unwrap();
        assert!(create_hicon_from_bgra(&pixels, 17).is_err());
    }
}
