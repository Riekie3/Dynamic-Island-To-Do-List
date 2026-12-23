//! Calendar names of the user's Windows language (`CultureInfo.CurrentCulture` in the C# app).

use windows::Win32::Globalization::{
    GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_SMONTHNAME1, LOCALE_SSHORTESTDAYNAME1,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::PCWSTR;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarNames {
    /// 0 is Sunday.
    pub first_weekday: u32,
    /// Shortest day names, Sunday first.
    pub days: [String; 7],
    pub months: [String; 12],
}

/// One value of the user's locale; empty when Windows has none.
fn info(kind: u32) -> String {
    let mut buffer = [0u16; 80];
    // SAFETY: a null name means the user's locale; the buffer length is passed with the slice.
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut buffer)) };
    String::from_utf16_lossy(&buffer[..n.saturating_sub(1) as usize])
}

pub fn calendar_names() -> CalendarNames {
    // Windows counts from Monday (0), both here and in the numbering of the day names.
    let first: u32 = info(LOCALE_IFIRSTDAYOFWEEK).parse().unwrap_or(0);
    CalendarNames {
        first_weekday: (first + 1) % 7,
        days: std::array::from_fn(|i| info(LOCALE_SSHORTESTDAYNAME1 + ((i as u32 + 6) % 7))),
        months: std::array::from_fn(|i| info(LOCALE_SMONTHNAME1 + i as u32)),
    }
}

/// The local date: year, month, day.
pub fn today() -> (i32, u32, u32) {
    // SAFETY: the call only returns a structure.
    let now = unsafe { GetLocalTime() };
    (
        i32::from(now.wYear),
        u32::from(now.wMonth),
        u32::from(now.wDay),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_gives_every_name() {
        let names = calendar_names();
        assert!(names.first_weekday < 7);
        assert!(names.days.iter().all(|d| !d.is_empty()), "{names:?}");
        assert!(names.months.iter().all(|m| !m.is_empty()), "{names:?}");
        assert_ne!(names.days[0], names.days[1]);
    }
}
