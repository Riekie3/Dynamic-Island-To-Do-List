//! Wheel sums, the thumb, content that shrinks, and the sideways strip.

use super::*;
use crate::theme::Theme;
use crate::widget::{Spacer, Stack, WidgetHost};
use crate::window::Modifiers;

fn tall(height: f32) -> Box<dyn Widget> {
    let mut stack = Stack::vertical().with_spacing(0.0);
    stack.push(Box::new(Spacer::new(100.0, height)));
    Box::new(stack)
}

fn host(root: Box<dyn Widget>, width: f32, height: f32) -> WidgetHost {
    let mut host = WidgetHost::new(root);
    host.layout(Rect::from_xywh(0.0, 0.0, width, height));
    host
}

fn view(host: &WidgetHost) -> &ScrollView {
    host.root().as_any().downcast_ref().expect("a scroll view")
}

fn send(host: &mut WidgetHost, event: Event) {
    host.handle_event(event, None, &Theme::dark());
}

fn wheel(host: &mut WidgetHost, delta: i32) {
    let (x, y) = (20.0, 20.0);
    send(host, Event::MouseWheel { delta, x, y });
}

#[test]
fn small_wheel_steps_add_up() {
    let mut host = host(Box::new(ScrollView::new(tall(500.0))), 100.0, 100.0);
    // 40 steps of 3: one notch in all.
    for _ in 0..40 {
        wheel(&mut host, -3);
    }
    assert!((view(&host).scroll_y() - 48.0).abs() < 0.01);
    wheel(&mut host, 1);
    assert!((view(&host).scroll_y() - 47.6).abs() < 0.01);
    wheel(&mut host, -12_000);
    assert_eq!(view(&host).scroll_y(), 400.0);
}

#[test]
fn the_thumb_is_as_long_as_the_share_shown_but_not_tiny() {
    let mut host = host(Box::new(ScrollView::new(tall(200.0))), 100.0, 100.0);
    assert_eq!(view(&host).thumb().map(|t| t.height()), Some(50.0));
    let (left, right) = view(&host).thumb().map(|t| (t.left, t.right)).unwrap();
    assert_eq!((left, right), (92.0, 100.0));
    let modifiers = Modifiers::default();
    let button = MouseButton::Left;
    send(
        &mut host,
        Event::MouseDown {
            button,
            x: 96.0,
            y: 10.0,
            modifiers,
        },
    );
    send(&mut host, Event::MouseMove { x: 96.0, y: 35.0 });
    assert_eq!(view(&host).scroll_y(), 50.0, "half the way of the thumb");
    send(
        &mut host,
        Event::MouseUp {
            button,
            x: 96.0,
            y: 35.0,
            modifiers,
        },
    );
    assert_eq!(host.captured(), None);
    let long = host_of_height(100_000.0);
    assert_eq!(view(&long).thumb().map(|t| t.height()), Some(MIN_THUMB));
}

fn host_of_height(height: f32) -> WidgetHost {
    host(Box::new(ScrollView::new(tall(height))), 100.0, 100.0)
}

#[test]
fn shrinking_content_pulls_the_offset_back() {
    let mut host = host_of_height(400.0);
    wheel(&mut host, -12_000);
    assert_eq!(view(&host).scroll_y(), 300.0);
    let set = |host: &mut WidgetHost, height: f32| {
        let view = host.root_mut().as_any_mut().downcast_mut::<ScrollView>();
        let stack = view
            .unwrap()
            .child_mut()
            .as_any_mut()
            .downcast_mut::<Stack>();
        let child = &mut stack.unwrap().children_mut()[0];
        child.widget = Box::new(Spacer::new(100.0, height));
        host.layout(Rect::from_xywh(0.0, 0.0, 100.0, 100.0));
    };
    set(&mut host, 150.0);
    assert_eq!(view(&host).scroll_y(), 50.0);
    set(&mut host, 80.0);
    assert_eq!(view(&host).scroll_y(), 0.0);
    assert_eq!(view(&host).thumb(), None);
}

#[test]
fn the_wheel_over_the_strip_moves_it_sideways() {
    let row = ScrollRow::new(Box::new(Spacer::new(300.0, 28.0)));
    let mut host = host(Box::new(row), 100.0, 28.0);
    let row = |host: &WidgetHost| {
        let row = host.root().as_any().downcast_ref::<ScrollRow>();
        row.unwrap().scroll_x()
    };
    wheel(&mut host, -120);
    assert_eq!(row(&host), 40.0);
    wheel(&mut host, -12_000);
    assert_eq!(row(&host), 200.0);
    wheel(&mut host, 120);
    assert_eq!(row(&host), 160.0);
}
