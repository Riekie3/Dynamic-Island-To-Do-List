//! Typing, clusters, undo, the length limit, paste, the mouse and handed-over keys, with `aé👨‍👩‍👧买`.

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_BACK, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP, VK_V, VK_X, VK_Y,
    VK_Z,
};

use super::*;
use crate::theme::Theme;
use crate::widget::{Clicked, WidgetHost};

/// `a`, an `é` of two code points, a family of five, and a Chinese word.
const SAMPLE: &str = "ae\u{301}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}买";
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

#[derive(Clone, Default)]
struct Fake(Rc<RefCell<String>>);

impl Clipboard for Fake {
    fn get_text(&mut self, _owner: Option<HWND>) -> Option<String> {
        Some(self.0.borrow().clone())
    }

    fn set_text(&mut self, _owner: Option<HWND>, text: &str) -> bool {
        *self.0.borrow_mut() = text.to_owned();
        true
    }
}

struct Rig {
    host: WidgetHost,
    clip: Fake,
}

impl Rig {
    fn new(text: &str, build: impl FnOnce(TextBox) -> TextBox) -> Self {
        let clip = Fake::default();
        let field = TextBox::new(BoxStyle::Field, "Title", text)
            .clipboard(Box::new(clip.clone()))
            .on_change(ActionId(1));
        let field = build(field);
        let id = field.id();
        let mut host = WidgetHost::new(Box::new(field));
        host.layout(Rect::from_xywh(0.0, 0.0, 400.0, 34.0));
        host.set_focus(Some(id), None, &Theme::dark());
        Self { host, clip }
    }

    fn field(&self) -> &TextBox {
        self.host
            .root()
            .as_any()
            .downcast_ref()
            .expect("a text box")
    }

    fn text(&self) -> String {
        self.field().text().to_owned()
    }

    fn send(&mut self, event: Event) {
        self.host.handle_event(event, None, &Theme::dark());
    }

    fn key(&mut self, vk: u16, ctrl: bool, shift: bool) {
        let modifiers = Modifiers {
            shift,
            ctrl,
            alt: false,
        };
        let vk = u32::from(vk);
        self.send(Event::KeyDown { vk, modifiers });
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.send(Event::Char(c));
        }
    }
}

#[test]
fn the_caret_steps_over_whole_characters() {
    let mut rig = Rig::new(SAMPLE, |f| f);
    let mut stops = Vec::new();
    rig.key(VK_HOME.0, false, false);
    for _ in 0..4 {
        rig.key(VK_RIGHT.0, false, false);
        stops.push(rig.field().editor().caret());
    }
    let e = "ae\u{301}".len();
    assert_eq!(stops, [1, e, e + FAMILY.len(), SAMPLE.len()]);
    rig.key(VK_LEFT.0, false, false);
    rig.key(VK_BACK.0, false, false);
    assert_eq!(rig.text(), "ae\u{301}买", "the whole family goes at once");
    rig.key(VK_BACK.0, false, false);
    assert_eq!(rig.text(), "a买", "and the letter with its accent");
}

#[test]
fn a_typed_run_is_one_undo_step_and_a_paste_its_own() {
    let mut rig = Rig::new("", |f| f);
    rig.type_text(SAMPLE);
    assert_eq!(rig.text(), SAMPLE);
    *rig.clip.0.borrow_mut() = "XY".into();
    rig.key(VK_V.0, true, false);
    rig.type_text("z");
    assert_eq!(rig.text(), format!("{SAMPLE}XYz"));
    rig.key(VK_Z.0, true, false);
    assert_eq!(rig.text(), format!("{SAMPLE}XY"));
    rig.key(VK_Z.0, true, false);
    assert_eq!(rig.text(), SAMPLE);
    rig.key(VK_Z.0, true, false);
    assert_eq!(rig.text(), "");
    rig.key(VK_Y.0, true, false);
    assert_eq!(rig.text(), SAMPLE);
    // Moving the caret ends a run.
    rig.key(VK_HOME.0, false, false);
    rig.type_text("12");
    rig.key(VK_Z.0, true, false);
    assert_eq!(rig.text(), SAMPLE);
}

#[test]
fn the_limit_counts_utf16_units_and_never_cuts_a_character() {
    // "a" 1 + "é" 2 + family 8 = 11 units; the Chinese word would be the twelfth.
    let mut rig = Rig::new("", |f| f.max_units(11));
    *rig.clip.0.borrow_mut() = SAMPLE.into();
    rig.key(VK_V.0, true, false);
    assert_eq!(rig.text(), format!("ae\u{301}{FAMILY}"));
    rig.type_text("x");
    assert_eq!(rig.text(), format!("ae\u{301}{FAMILY}"));
    let mut rig = Rig::new("", |f| f.max_units(10));
    *rig.clip.0.borrow_mut() = SAMPLE.into();
    rig.key(VK_V.0, true, false);
    assert_eq!(rig.text(), "ae\u{301}", "no half family");
}

#[test]
fn pasted_line_breaks_become_spaces() {
    let mut rig = Rig::new("", |f| f);
    *rig.clip.0.borrow_mut() = "one\r\ntwo\nthree\tfour".into();
    rig.key(VK_V.0, true, false);
    assert_eq!(rig.text(), "one two three four");
}

#[test]
fn cut_copy_paste_and_altgr() {
    let mut rig = Rig::new(SAMPLE, |f| f);
    rig.key(VK_A.0, true, false);
    rig.key(VK_X.0, true, false);
    assert_eq!(
        (rig.text().as_str(), rig.clip.0.borrow().as_str()),
        ("", SAMPLE)
    );
    rig.key(VK_V.0, true, false);
    rig.key(VK_V.0, true, false);
    assert_eq!(rig.text(), format!("{SAMPLE}{SAMPLE}"));
    // AltGr+V is Ctrl+Alt: it pastes nothing and the character it gives is typed.
    let modifiers = Modifiers {
        shift: false,
        ctrl: true,
        alt: true,
    };
    let vk = u32::from(VK_V.0);
    rig.send(Event::KeyDown { vk, modifiers });
    rig.send(Event::Char('@'));
    assert_eq!(rig.text(), format!("{SAMPLE}{SAMPLE}@"));
}

#[test]
fn double_click_takes_a_word_and_dragging_scrolls() {
    let long = "alpha beta gamma delta ".repeat(10);
    let mut rig = Rig::new(&long, |f| f);
    rig.key(VK_HOME.0, false, false);
    assert_eq!(rig.field().scroll(), 0.0);
    let at = |x| (x, 17.0);
    let (x, y) = at(20.0);
    let modifiers = Modifiers::default();
    let button = MouseButton::Left;
    rig.send(Event::MouseDoubleClick {
        button,
        x,
        y,
        modifiers,
    });
    assert_eq!(rig.field().editor().selected(), "alpha");
    rig.send(Event::MouseDown {
        button,
        x,
        y,
        modifiers,
    });
    rig.send(Event::MouseMove { x: 900.0, y });
    assert!(rig.field().scroll() > 0.0);
    assert!(rig.field().editor().selected().len() > 40);
    rig.send(Event::MouseUp {
        button,
        x: 900.0,
        y,
        modifiers,
    });
    rig.key(VK_END.0, false, false);
    assert!(rig.field().scroll() > 500.0);
    rig.key(VK_A.0, true, false);
    rig.type_text("short");
    assert_eq!(rig.field().scroll(), 0.0, "no gap is left after the text");
}

#[test]
fn the_owner_takes_its_keys_and_hears_of_changes() {
    let mut rig = Rig::new("", |f| f.on_preview_key(VK_RETURN.0, false, ActionId(9)));
    rig.type_text("a");
    assert_eq!(rig.host.take_clicked(), [Clicked(ActionId(1))]);
    rig.key(VK_RETURN.0, false, false);
    assert_eq!(rig.host.take_clicked(), [Clicked(ActionId(9))]);
    rig.key(VK_LEFT.0, false, false);
    assert!(rig.host.take_clicked().is_empty(), "moving is no change");
}

fn area(text: &str) -> Rig {
    let mut rig = Rig::new(text, |f| f.area());
    rig.host.layout(Rect::from_xywh(0.0, 0.0, 200.0, 96.0));
    rig
}

fn height_of(text: &str) -> f32 {
    let mut field = TextBox::new(BoxStyle::Field, "Notes", text).area();
    let constraints = Constraints {
        max_width: 200.0,
        ..Constraints::UNBOUNDED
    };
    field.measure(constraints).height
}

fn caret_of(rig: &Rig) -> usize {
    rig.field().editor().caret()
}

#[test]
fn the_area_grows_from_52_to_96() {
    assert_eq!(height_of(""), 52.0);
    assert_eq!(height_of("one"), 52.0);
    let three = height_of("one\r\ntwo\r\nthree");
    assert!(three > 52.0 && three < 96.0, "{three}");
    assert!(height_of("one\r\ntwo\r\n") > height_of("one\r\ntwo"));
    assert_eq!(height_of(&"line\r\n".repeat(20)), 96.0);
    assert!(height_of(&"a long note that has to wrap ".repeat(4)) > 52.0);
}

#[test]
fn line_breaks_are_stored_as_crlf() {
    let mut rig = area("a");
    rig.key(VK_RETURN.0, false, false);
    rig.type_text("b");
    *rig.clip.0.borrow_mut() = "\nc\r\nd\re".into();
    rig.key(VK_V.0, true, false);
    assert_eq!(rig.text(), "a\r\nb\r\nc\r\nd\r\ne");
    // One Backspace takes a whole break.
    rig.key(VK_BACK.0, false, false);
    rig.key(VK_BACK.0, false, false);
    assert_eq!(rig.text(), "a\r\nb\r\nc\r\nd");
}

#[test]
fn up_and_down_keep_the_column_and_home_and_end_keep_the_line() {
    let text = "abcdefgh\r\nab\r\nabcdefgh";
    let mut rig = area(text);
    rig.key(VK_HOME.0, true, false);
    for _ in 0..6 {
        rig.key(VK_RIGHT.0, false, false);
    }
    rig.key(VK_DOWN.0, false, false);
    assert_eq!(
        caret_of(&rig),
        "abcdefgh\r\nab".len(),
        "the short line ends first"
    );
    rig.key(VK_DOWN.0, false, false);
    assert_eq!(
        caret_of(&rig),
        "abcdefgh\r\nab\r\nabcdef".len(),
        "the column is back"
    );
    rig.key(VK_UP.0, false, false);
    rig.key(VK_HOME.0, false, false);
    assert_eq!(caret_of(&rig), "abcdefgh\r\n".len());
    rig.key(VK_END.0, false, false);
    assert_eq!(caret_of(&rig), "abcdefgh\r\nab".len());
    rig.key(VK_END.0, true, false);
    assert_eq!(caret_of(&rig), text.len());
}

#[test]
fn end_stays_on_a_wrapped_line_and_the_caret_is_scrolled_to() {
    let text = "a long note that has to wrap ".repeat(12);
    let mut rig = area(&text);
    rig.key(VK_HOME.0, true, false);
    assert_eq!(rig.field().scroll(), 0.0);
    rig.key(VK_END.0, false, false);
    let end = caret_of(&rig);
    assert!(end > 5 && end < 60, "{end}");
    rig.key(VK_HOME.0, false, false);
    assert_eq!(caret_of(&rig), 0, "still the first line");
    rig.key(VK_END.0, true, false);
    assert!(rig.field().scroll() > 50.0);
    rig.send(Event::MouseWheel {
        delta: 12_000,
        x: 10.0,
        y: 10.0,
    });
    assert_eq!(rig.field().scroll(), 0.0);
}

#[test]
fn ctrl_enter_and_escape_go_to_the_owner() {
    let mut rig = Rig::new("a", |f| {
        f.area()
            .on_preview_key(VK_RETURN.0, true, ActionId(5))
            .on_preview_key(0x1B, false, ActionId(6))
    });
    rig.key(VK_RETURN.0, true, false);
    rig.key(0x1B, false, false);
    assert_eq!(
        rig.host.take_clicked(),
        [Clicked(ActionId(5)), Clicked(ActionId(6))]
    );
    assert_eq!(rig.text(), "a");
}
