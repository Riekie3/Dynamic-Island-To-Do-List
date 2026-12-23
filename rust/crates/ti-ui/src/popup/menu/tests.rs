//! Keys, letters and the pointer in a menu.

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_END, VK_HOME, VK_RETURN, VK_UP};

use super::*;
use crate::theme::Theme;
use crate::widget::{Clicked, WidgetHost};
use crate::window::Modifiers;

fn menu() -> WidgetHost {
    let entry = |n, label: &str| Some(MenuEntry::new(ActionId(n), label));
    let menu = MenuList::new([
        entry(1, "Edit"),
        Some(MenuEntry::new(ActionId(2), "Start focus").enabled_if(false)),
        entry(3, "Delete"),
        None,
        entry(4, "Duplicate"),
    ]);
    let id = menu.id();
    let mut host = WidgetHost::new(Box::new(menu));
    host.layout(Rect::from_xywh(0.0, 0.0, 180.0, 200.0));
    host.set_focus(Some(id), None, &Theme::dark());
    host
}

fn list(host: &WidgetHost) -> &MenuList {
    host.root().as_any().downcast_ref().expect("a menu")
}

fn key(host: &mut WidgetHost, vk: u16) -> Option<usize> {
    let event = Event::KeyDown {
        vk: u32::from(vk),
        modifiers: Modifiers::default(),
    };
    host.handle_event(event, None, &Theme::dark());
    list(host).highlighted()
}

fn letter(host: &mut WidgetHost, c: char) -> Option<usize> {
    host.handle_event(Event::Char(c), None, &Theme::dark());
    list(host).highlighted()
}

#[test]
fn arrows_skip_the_disabled_and_the_line_and_wrap() {
    let mut host = menu();
    assert_eq!(key(&mut host, VK_DOWN.0), Some(0));
    assert_eq!(key(&mut host, VK_DOWN.0), Some(2));
    assert_eq!(key(&mut host, VK_DOWN.0), Some(4));
    assert_eq!(key(&mut host, VK_DOWN.0), Some(0));
    assert_eq!(key(&mut host, VK_UP.0), Some(4));
    assert_eq!(key(&mut host, VK_HOME.0), Some(0));
    assert_eq!(key(&mut host, VK_END.0), Some(4));
    let mut host = menu();
    assert_eq!(key(&mut host, VK_UP.0), Some(4));
}

#[test]
fn enter_chooses_and_letters_go_round() {
    let mut host = menu();
    key(&mut host, VK_RETURN.0);
    assert!(host.take_clicked().is_empty(), "nothing is highlighted");
    assert_eq!(letter(&mut host, 'd'), Some(2));
    assert_eq!(letter(&mut host, 'D'), Some(4));
    assert_eq!(letter(&mut host, 'd'), Some(2));
    assert_eq!(
        letter(&mut host, 's'),
        Some(2),
        "a disabled entry is no target"
    );
    key(&mut host, VK_RETURN.0);
    assert_eq!(host.take_clicked(), [Clicked(ActionId(3))]);
}

#[test]
fn the_pointer_highlights_and_the_release_chooses() {
    let mut host = menu();
    let middle = |host: &WidgetHost, i| {
        let row = list(host).row(i);
        (row.left + 5.0, (row.top + row.bottom) / 2.0)
    };
    let (x, y) = middle(&host, 2);
    host.handle_event(Event::MouseMove { x, y }, None, &Theme::dark());
    assert_eq!(list(&host).highlighted(), Some(2));
    let (x, y) = middle(&host, 1);
    host.handle_event(Event::MouseMove { x, y }, None, &Theme::dark());
    assert_eq!(list(&host).highlighted(), None);
    let (x, y) = middle(&host, 4);
    let up = Event::MouseUp {
        button: MouseButton::Right,
        x,
        y,
        modifiers: Modifiers::default(),
    };
    host.handle_event(up, None, &Theme::dark());
    assert_eq!(host.take_clicked(), [Clicked(ActionId(4))]);
}
