//! Tab order, wrap-around, radio groups, hidden and removed widgets, and when the ring shows.

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RIGHT, VK_SPACE, VK_TAB};

use super::*;
use crate::controls::{Button, ButtonStyle};
use crate::widget::{ActionId, Show, Stack};
use crate::window::{Modifiers, MouseButton};

fn button(style: ButtonStyle, n: u32) -> Button {
    Button::new(style, ActionId(n)).label("x")
}

fn host(widgets: Vec<Box<dyn Widget>>) -> (WidgetHost, Vec<WidgetId>) {
    let ids = widgets.iter().map(|w| w.id()).collect();
    let mut stack = Stack::vertical();
    for widget in widgets {
        stack.push(widget);
    }
    let mut host = WidgetHost::new(Box::new(stack));
    host.layout(Rect::from_xywh(0.0, 0.0, 200.0, 300.0));
    (host, ids)
}

#[test]
fn a_click_on_nothing_leaves_the_focus_where_it_is() {
    let (mut host, ids) = three();
    let click = |host: &mut WidgetHost, x, y| {
        let event = Event::MouseDown {
            button: MouseButton::Left,
            x,
            y,
            modifiers: Modifiers::default(),
        };
        host.handle_event(event, None, &Theme::dark());
    };
    click(&mut host, 5.0, 40.0);
    assert_eq!(host.focused(), Some(ids[1]));
    click(&mut host, 190.0, 290.0);
    assert_eq!(host.focused(), Some(ids[1]));
}

fn key(host: &mut WidgetHost, vk: u16, shift: bool) {
    let modifiers = Modifiers {
        shift,
        ctrl: false,
        alt: false,
    };
    let event = Event::KeyDown {
        vk: u32::from(vk),
        modifiers,
    };
    host.handle_event(event, None, &Theme::dark());
}

fn tab(host: &mut WidgetHost) -> Option<WidgetId> {
    key(host, VK_TAB.0, false);
    host.focused()
}

fn three() -> (WidgetHost, Vec<WidgetId>) {
    host(
        (1..=3)
            .map(|n| Box::new(button(ButtonStyle::Text, n)) as Box<dyn Widget>)
            .collect(),
    )
}

#[test]
fn tab_goes_in_order_and_wraps_both_ways() {
    let (mut host, ids) = three();
    for &want in [&ids[0], &ids[1], &ids[2], &ids[0]] {
        assert_eq!(tab(&mut host), Some(want));
    }
    key(&mut host, VK_TAB.0, true);
    assert_eq!(host.focused(), Some(ids[2]));
}

#[test]
fn pill_buttons_disabled_and_hidden_widgets_are_skipped() {
    let hidden = Show::new(Box::new(button(ButtonStyle::Text, 3)), false);
    let (mut host, ids) = host(vec![
        Box::new(button(ButtonStyle::Text, 1)),
        Box::new(button(ButtonStyle::Pill, 2)),
        Box::new(hidden),
        Box::new(button(ButtonStyle::Text, 4).enabled_if(false)),
        Box::new(button(ButtonStyle::Text, 5)),
    ]);
    assert_eq!(tab(&mut host), Some(ids[0]));
    assert_eq!(tab(&mut host), Some(ids[4]));
    assert_eq!(tab(&mut host), Some(ids[0]));
}

#[test]
fn arrows_move_inside_a_radio_group_and_space_checks() {
    let segment = |n| button(ButtonStyle::Segment, n).group(1);
    let (mut host, ids) = host(vec![
        Box::new(button(ButtonStyle::Text, 1)),
        Box::new(segment(2)),
        Box::new(segment(3)),
        Box::new(segment(4)),
    ]);
    tab(&mut host);
    key(&mut host, VK_RIGHT.0, false);
    assert_eq!(host.focused(), Some(ids[0]), "no group, nothing moves");
    tab(&mut host);
    key(&mut host, VK_RIGHT.0, false);
    assert_eq!(host.focused(), Some(ids[2]));
    key(&mut host, VK_DOWN.0, false);
    key(&mut host, VK_DOWN.0, false);
    assert_eq!(host.focused(), Some(ids[1]), "wraps inside the group");
    key(&mut host, VK_LEFT.0, false);
    assert_eq!(host.focused(), Some(ids[3]));
    assert!(host.take_clicked().is_empty());
    key(&mut host, VK_SPACE.0, false);
    assert_eq!(host.take_clicked(), [Clicked(ActionId(4))]);
}

fn hide(host: &mut WidgetHost, index: usize) {
    let stack = host.root_mut().as_any_mut().downcast_mut::<Stack>();
    let child = &mut stack.expect("a stack").children_mut()[index];
    let show = child.widget.as_any_mut().downcast_mut::<Show>();
    show.expect("hideable").set_visible(false);
    host.layout(Rect::from_xywh(0.0, 0.0, 200.0, 300.0));
}

#[test]
fn focus_moves_to_a_neighbour_when_the_focused_widget_goes() {
    let shown = |n| Box::new(Show::new(Box::new(button(ButtonStyle::Text, n)), true));
    let widgets: Vec<Box<dyn Widget>> = vec![shown(1), shown(2), shown(3)];
    let (mut host, _) = host(widgets);
    let ids: Vec<WidgetId> = host.focus_order().iter().map(|s| s.id).collect();
    tab(&mut host);
    tab(&mut host);
    hide(&mut host, 1);
    assert_eq!(host.focused(), Some(ids[2]), "the next one");
    hide(&mut host, 2);
    assert_eq!(
        host.focused(),
        Some(ids[0]),
        "none after it: the one before"
    );
    hide(&mut host, 0);
    assert_eq!(host.focused(), None, "nothing left to hold it");
}

#[test]
fn the_ring_shows_after_keys_only() {
    let (mut host, ids) = three();
    let modifiers = Modifiers::default();
    host.handle_event(
        Event::MouseDown {
            button: MouseButton::Left,
            x: 5.0,
            y: 5.0,
            modifiers,
        },
        None,
        &Theme::dark(),
    );
    assert_eq!(host.focused(), Some(ids[0]));
    assert!(!host.keyboard());
    tab(&mut host);
    assert!(host.keyboard());
}
