//! February of a leap year with weeks from Sunday and from Monday, month changes, the mouse and the keys.

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};

use super::*;
use crate::theme::Theme;
use crate::widget::{Clicked, WidgetHost};
use crate::window::Modifiers;

fn names(first_weekday: u32) -> CalendarNames {
    CalendarNames {
        first_weekday,
        days: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].map(String::from),
        months: std::array::from_fn(|i| format!("M{}", i + 1)),
    }
}

fn calendar(first_weekday: u32, today: Date, selected: Option<Date>) -> Calendar {
    Calendar::new(names(first_weekday), today, selected, ActionId(1))
}

#[test]
fn dates_and_weekdays() {
    assert_eq!(Date::new(1970, 1, 1).weekday(), 4);
    assert_eq!(Date::new(2026, 12, 23).weekday(), 3);
    assert_eq!(Date::new(2028, 2, 28).add_days(1), Date::new(2028, 2, 29));
    assert_eq!(Date::new(2028, 2, 29).add_days(1), Date::new(2028, 3, 1));
    assert_eq!(Date::new(2026, 12, 31).add_days(1), Date::new(2027, 1, 1));
}

#[test]
fn february_of_a_leap_year_from_sunday_and_from_monday() {
    // 1 February 2028 is a Tuesday.
    let day = |d| Date::new(2028, 2, d);
    let sunday = month_grid(2028, 2, 0);
    assert_eq!(sunday[0], Date::new(2028, 1, 30));
    assert_eq!((sunday[2], sunday[30]), (day(1), day(29)));
    assert_eq!(sunday[41], Date::new(2028, 3, 11));
    let monday = month_grid(2028, 2, 1);
    assert_eq!(monday[0], Date::new(2028, 1, 31));
    assert_eq!((monday[1], monday[29]), (day(1), day(29)));
    assert_eq!(calendar(0, day(1), None).weekdays()[0], "Su");
    assert_eq!(
        calendar(1, day(1), None).weekdays(),
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
    );
}

#[test]
fn a_month_that_starts_on_the_first_weekday_has_no_lead() {
    // 1 February 2026 is a Sunday.
    assert_eq!(month_grid(2026, 2, 0)[0], Date::new(2026, 2, 1));
    assert_eq!(month_grid(2026, 2, 1)[0], Date::new(2026, 1, 26));
}

#[test]
fn day_kinds_title_and_month_changes() {
    let today = Date::new(2026, 12, 23);
    let mut c = calendar(1, today, Some(Date::new(2026, 12, 30)));
    assert_eq!(c.title(), "M12 2026");
    assert_eq!(c.kind(today), DayKind::Today);
    assert_eq!(c.kind(Date::new(2026, 12, 30)), DayKind::Selected);
    assert_eq!(c.kind(Date::new(2027, 1, 1)), DayKind::Other);
    assert_eq!(c.kind(Date::new(2026, 12, 1)), DayKind::Normal);
    c.change_month(1);
    assert_eq!(c.shown(), (2027, 1));
    c.change_month(-13);
    assert_eq!(c.shown(), (2025, 12));
}

fn host(c: Calendar) -> WidgetHost {
    let id = c.id();
    let mut host = WidgetHost::new(Box::new(c));
    host.layout(Rect::from_xywh(0.0, 0.0, 250.0, 231.0));
    host.set_focus(Some(id), None, &Theme::dark());
    host
}

fn get(host: &WidgetHost) -> &Calendar {
    host.root().as_any().downcast_ref().expect("a calendar")
}

fn key(host: &mut WidgetHost, vk: u16) {
    let event = Event::KeyDown {
        vk: u32::from(vk),
        modifiers: Modifiers::default(),
    };
    host.handle_event(event, None, &Theme::dark());
}

#[test]
fn clicks_pick_a_day_and_turn_the_page() {
    let mut host = host(calendar(0, Date::new(2028, 2, 10), None));
    let click = |host: &mut WidgetHost, at: Rect| {
        let event = Event::MouseUp {
            button: MouseButton::Left,
            x: at.left + 5.0,
            y: at.top + 5.0,
            modifiers: Modifiers::default(),
        };
        host.handle_event(event, None, &Theme::dark());
    };
    let next = get(&host).next_button();
    click(&mut host, next);
    assert_eq!(get(&host).shown(), (2028, 3));
    assert!(host.take_clicked().is_empty());
    let previous = get(&host).previous_button();
    click(&mut host, previous);
    let at = get(&host).day_rect(30);
    click(&mut host, at);
    assert_eq!(get(&host).chosen(), Some(Date::new(2028, 2, 29)));
    assert_eq!(host.take_clicked(), [Clicked(ActionId(1))]);
}

#[test]
fn arrows_walk_the_days_across_months() {
    let mut host = host(calendar(1, Date::new(2026, 12, 23), None));
    key(&mut host, VK_RETURN.0);
    assert!(host.take_clicked().is_empty());
    key(&mut host, VK_RIGHT.0);
    key(&mut host, VK_DOWN.0);
    key(&mut host, VK_DOWN.0);
    assert_eq!(get(&host).shown(), (2027, 1));
    key(&mut host, VK_UP.0);
    key(&mut host, VK_LEFT.0);
    key(&mut host, VK_RETURN.0);
    assert_eq!(get(&host).chosen(), Some(Date::new(2026, 12, 29)));
}
