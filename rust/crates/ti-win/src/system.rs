//! Windows settings the drawing code asks about.

use std::ffi::c_void;

use windows::Win32::Foundation::LPARAM;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::BOOL;

/// True when Windows' "Animation effects" setting is on (also when it cannot be read).
pub fn is_client_area_animation_enabled() -> bool {
    let mut enabled = BOOL::from(true);
    // SAFETY: `enabled` is a valid BOOL out buffer for SPI_GETCLIENTAREAANIMATION.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut BOOL as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_err() || enabled.as_bool()
}

/// The setting's name in a `WM_SETTINGCHANGE` message, if it carries one.
///
/// # Safety
/// Only call this while handling `WM_SETTINGCHANGE`, with the `lparam` Windows supplied.
pub unsafe fn setting_change_name(lparam: LPARAM) -> Option<String> {
    if lparam.0 == 0 {
        return None;
    }
    let ptr = lparam.0 as *const u16;
    let mut len = 0usize;
    // SAFETY: Windows passes a null-terminated UTF-16 string; reading stops at 256 as a safety bound.
    unsafe {
        while len < 256 && *ptr.add(len) != 0 {
            len += 1;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            ptr, len,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_change_name_reads_nothing_and_a_name() {
        // SAFETY: a null LPARAM is never read.
        assert_eq!(unsafe { setting_change_name(LPARAM(0)) }, None);
        let wide: Vec<u16> = "ImmersiveColorSet\0".encode_utf16().collect();
        // SAFETY: `wide` is null-terminated and outlives the call.
        let name = unsafe { setting_change_name(LPARAM(wide.as_ptr() as isize)) };
        assert_eq!(name.as_deref(), Some("ImmersiveColorSet"));
    }
}
