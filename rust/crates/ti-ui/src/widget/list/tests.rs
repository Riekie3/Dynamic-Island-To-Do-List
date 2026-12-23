//! 500 rows of different heights: jumps, inserts, removals, a height change, the focused row and how few rows exist.

use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::UI::Input::KeyboardAndMouse::VK_TAB;

use super::*;
use crate::controls::{Button, ButtonStyle};
use crate::theme::Theme;
use crate::widget::{ActionId, WidgetHost};
use crate::window::Modifiers;

struct Rows {
    keys: Vec<u32>,
    /// Rows built so far.
    built: Rc<Cell<usize>>,
    /// One row may be made taller than its own height.
    tall: Option<u32>,
}

fn height(key: u32) -> f32 {
    20.0 + (key % 7) as f32 * 6.0
}

impl RowSource<u32> for Rows {
    fn keys(&self) -> &[u32] {
        &self.keys
    }

    fn build(&mut self, key: u32) -> Box<dyn Widget> {
        self.built.set(self.built.get() + 1);
        let tall = if self.tall == Some(key) { 100.0 } else { 0.0 };
        let button = Button::new(ButtonStyle::Text, ActionId(key))
            .label("row")
            .size(None, Some(height(key) + tall));
        Box::new(button)
    }
}

type List = VirtualList<u32, Rows>;

struct Rig {
    host: WidgetHost,
    built: Rc<Cell<usize>>,
}

impl Rig {
    fn new() -> Self {
        let built = Rc::new(Cell::new(0));
        let rows = Rows {
            keys: (0..500).collect(),
            built: built.clone(),
            tall: None,
        };
        let mut host = WidgetHost::new(Box::new(VirtualList::new(rows, 38.0)));
        host.layout(Self::area());
        Self { host, built }
    }

    fn area() -> Rect {
        Rect::from_xywh(0.0, 0.0, 300.0, 200.0)
    }

    fn list(&self) -> &List {
        self.host.root().as_any().downcast_ref().expect("a list")
    }

    fn list_mut(&mut self) -> &mut List {
        self.host
            .root_mut()
            .as_any_mut()
            .downcast_mut()
            .expect("a list")
    }

    fn change(&mut self, edit: impl FnOnce(&mut List)) {
        edit(self.list_mut());
        self.host.layout(Self::area());
    }

    fn wheel(&mut self, delta: i32) {
        let event = Event::MouseWheel {
            delta,
            x: 50.0,
            y: 50.0,
        };
        self.host.handle_event(event, None, &Theme::dark());
    }

    /// The first visible row and where its top is.
    fn first(&self) -> (u32, f32) {
        let key = self.list().first_visible().expect("a row");
        (key, self.list().row_bounds(key).expect("built").top)
    }
}

#[test]
fn only_what_is_seen_is_built() {
    let rig = Rig::new();
    assert!(rig.built.get() < 30, "{}", rig.built.get());
    assert!(rig.list().built() < 30);
    assert_eq!(rig.first(), (0, 0.0));
}

#[test]
fn a_jump_to_the_end_and_back() {
    let mut rig = Rig::new();
    rig.wheel(-1_000_000);
    let last = rig.list().row_bounds(499).expect("the last row is there");
    assert!((last.bottom - 200.0).abs() < 0.01, "{}", last.bottom);
    assert!(rig.list().built() < 30);
    rig.wheel(1_000_000);
    assert_eq!(rig.first(), (0, 0.0));
    assert!(rig.built.get() < 40, "{}", rig.built.get());
}

#[test]
fn the_first_visible_row_stays_put() {
    let mut rig = Rig::new();
    rig.wheel(-1200);
    let (key, top) = rig.first();
    assert!(key > 5);
    let stays = |rig: &Rig| {
        assert_eq!(rig.first(), (key, top));
    };
    rig.change(|list| list.source_mut().keys.insert(0, 900));
    stays(&rig);
    rig.change(|list| list.source_mut().keys.retain(|&k| k != 900 && k != 1));
    stays(&rig);
    // A row above grows.
    rig.change(|list| {
        list.source_mut().tall = Some(key - 1);
        list.rebuild(key - 1);
    });
    stays(&rig);
    // The anchor itself goes: the next row takes its place at the top.
    rig.change(|list| list.source_mut().keys.retain(|&k| k != key));
    assert_eq!(rig.first().0, key + 1);
}

#[test]
fn a_changed_height_moves_the_rows_below() {
    let mut rig = Rig::new();
    let below = rig.list().row_bounds(2).expect("built").top;
    rig.change(|list| {
        list.source_mut().tall = Some(1);
        list.rebuild(1);
    });
    assert_eq!(rig.list().row_bounds(2).expect("built").top, below + 100.0);
}

#[test]
fn the_focused_and_the_pinned_row_are_kept() {
    let mut rig = Rig::new();
    let tab = Event::KeyDown {
        vk: u32::from(VK_TAB.0),
        modifiers: Modifiers::default(),
    };
    rig.host.handle_event(tab, None, &Theme::dark());
    let focused = rig.host.focused().expect("the first row");
    rig.change(|list| list.pin(Some(3)));
    rig.wheel(-100_000);
    assert!(rig.list().row_bounds(0).is_some());
    assert!(rig.list().row_bounds(3).is_some());
    assert!(rig.list().row_bounds(20).is_none());
    assert_eq!(rig.host.focused(), Some(focused));
    assert!(rig.list().built() < 30);
}

#[test]
fn tab_walks_down_the_list_and_keeps_the_row_in_view() {
    let mut rig = Rig::new();
    for _ in 0..40 {
        let tab = Event::KeyDown {
            vk: u32::from(VK_TAB.0),
            modifiers: Modifiers::default(),
        };
        rig.host.handle_event(tab, None, &Theme::dark());
        rig.host.layout(Rig::area());
    }
    let row = rig.list().row_bounds(39).expect("the fortieth row");
    assert!(row.top >= -0.01 && row.bottom <= 200.01, "{row:?}");
}

#[test]
fn scroll_into_view_reaches_a_far_row() {
    let mut rig = Rig::new();
    rig.list_mut().scroll_into_view(250);
    let row = rig.list().row_bounds(250).expect("built");
    assert!(row.top >= -0.01 && row.bottom <= 200.01, "{row:?}");
    rig.list_mut().scroll_into_view(10);
    let row = rig.list().row_bounds(10).expect("built");
    assert!(row.top.abs() < 0.01, "{row:?}");
}
