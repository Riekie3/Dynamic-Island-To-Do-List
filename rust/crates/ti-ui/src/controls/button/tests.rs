//! Size and colours of every style in each state, against the XAML.

use super::*;
use crate::graphics::OffscreenSurface;
use crate::widget::{Clicked, WidgetHost};
use crate::window::Modifiers;

const SOFT: Color = argb(0x33, 10, 20, 30);
const STRONG: Color = argb(0xFF, 10, 20, 30);

fn of(style: ButtonStyle, set: impl FnOnce(&mut State)) -> Look {
    let mut s = State::default();
    set(&mut s);
    look(style, s, &Theme::dark(), SOFT, STRONG)
}

fn size(mut b: Button) -> (f32, f32) {
    let s = b.measure(Constraints::UNBOUNDED);
    (s.width, s.height)
}

fn text_width(text: &str, font: f32, semi_bold: bool) -> f32 {
    let style = TextStyle::body(font, Color::WHITE)
        .with_semi_bold(semi_bold)
        .with_ellipsis(false);
    measure_text(text, 4000.0, 40.0, &style).width.ceil()
}

#[test]
fn fixed_sizes_are_those_of_the_xaml() {
    use ButtonStyle as B;
    let button = |style| Button::new(style, ActionId(1)).label("x");
    assert_eq!(size(button(B::Icon)), (32.0, 32.0));
    assert_eq!(size(button(B::SmallIcon)), (30.0, 30.0));
    assert_eq!(size(button(B::PrimaryRound)), (36.0, 36.0));
    assert_eq!(size(button(B::Swatch)), (28.0, 28.0));
    assert_eq!(size(button(B::Day)), (34.0, 30.0));
    assert_eq!(
        size(button(B::Icon).size(Some(28.0), Some(28.0))),
        (28.0, 28.0)
    );
}

#[test]
fn text_buttons_are_their_text_plus_the_padding() {
    use ButtonStyle as B;
    for (style, height, pad, font, bold) in [
        (B::Pill, 30.0, 24.0, 12.0, true),
        (B::PillPrimary, 30.0, 24.0, 12.0, true),
        (B::Text, 32.0, 32.0, 13.0, true),
        (B::PrimaryText, 32.0, 32.0, 13.0, true),
        (B::DangerText, 32.0, 32.0, 13.0, true),
        (B::Link, 28.0, 20.0, 13.0, true),
        (B::ChoiceChip, 28.0, 22.0, 12.0, false),
        (B::ListChip, 28.0, 22.0, 12.0, false),
        (B::ListDropdown, 32.0, 24.0, 13.0, false),
        (B::ListMenuItem, 32.0, 16.0, 13.0, false),
        (B::Segment, 28.0, 0.0, 12.0, false),
    ] {
        let got = size(Button::new(style, ActionId(1)).label("Medium"));
        assert_eq!(
            got,
            (text_width("Medium", font, bold) + pad, height),
            "{style:?}"
        );
    }
}

#[test]
fn a_list_chip_adds_its_dot_and_count() {
    let chip = Button::new(ButtonStyle::ListChip, ActionId(1)).parts(vec![
        Part::Dot {
            color: STRONG,
            size: 6.0,
            gap: 6.0,
        },
        Part::text("Work"),
        Part::Text {
            text: "3".into(),
            secondary: true,
            gap: 0.0,
            max_width: f32::INFINITY,
            fill: false,
        },
    ]);
    let expected =
        11.0 + 6.0 + 6.0 + text_width("Work", 12.0, false) + text_width("3", 12.0, false) + 11.0;
    assert_eq!(size(chip), (expected, 28.0));
}

#[test]
fn icon_buttons_change_on_hover_press_and_disabled() {
    let t = Theme::dark();
    let rest = of(ButtonStyle::Icon, |_| {});
    assert_eq!(
        (rest.fill.a, rest.text, rest.opacity),
        (0.0, t.text_secondary, 1.0)
    );
    let hover = of(ButtonStyle::Icon, |s| s.hover = true);
    assert_eq!((hover.fill, hover.text), (t.surface_raised, t.text_primary));
    let pressed = of(ButtonStyle::Icon, |s| (s.hover, s.pressed) = (true, true));
    assert_eq!(pressed.fill, t.surface_pressed);
    assert_eq!(of(ButtonStyle::Icon, |s| s.disabled = true).opacity, 0.35);
    assert_eq!(
        of(ButtonStyle::SmallIcon, |s| s.hover = true).fill,
        t.surface_pressed
    );
    assert_eq!(
        of(ButtonStyle::SmallIcon, |s| s.disabled = true).opacity,
        0.3
    );
}

#[test]
fn accent_and_pill_buttons() {
    let t = Theme::dark();
    let round = |set: fn(&mut State)| of(ButtonStyle::PrimaryRound, set).fill;
    assert_eq!(round(|_| {}), t.accent);
    assert_eq!(round(|s| s.hover = true), t.accent_hover);
    assert_eq!(
        round(|s| (s.hover, s.pressed) = (true, true)),
        t.accent_pressed
    );

    let pill = of(ButtonStyle::Pill, |_| {});
    assert_eq!(
        (pill.fill, pill.text),
        (argb(0x26, 255, 255, 255), mascot::ISLAND_TEXT)
    );
    assert_eq!(
        of(ButtonStyle::Pill, |s| s.hover = true).fill,
        argb(0x40, 255, 255, 255)
    );
    assert_eq!(
        of(ButtonStyle::Pill, |s| (s.hover, s.pressed) = (true, true)).opacity,
        0.8
    );

    let main = of(ButtonStyle::PillPrimary, |_| {});
    assert_eq!((main.fill, main.text), (t.accent, t.on_accent));
    assert_eq!(
        of(ButtonStyle::PillPrimary, |s| s.hover = true).opacity,
        0.88
    );
    assert_eq!(
        of(ButtonStyle::PillPrimary, |s| (s.hover, s.pressed) =
            (true, true))
        .opacity,
        0.7
    );
}

#[test]
fn text_button_colours_and_states() {
    let t = Theme::dark();
    let colours = |style| {
        let l = of(style, |_| {});
        (l.fill, l.text)
    };
    assert_eq!(
        colours(ButtonStyle::Text),
        (t.surface_raised, t.text_primary)
    );
    assert_eq!(colours(ButtonStyle::PrimaryText), (t.accent, t.on_accent));
    assert_eq!(
        colours(ButtonStyle::DangerText),
        (t.overdue, rgb(255, 255, 255))
    );
    assert_eq!(colours(ButtonStyle::Link), (CLEAR, t.accent));
    assert_eq!(of(ButtonStyle::Text, |s| s.hover = true).opacity, 0.88);
    assert_eq!(
        of(ButtonStyle::Text, |s| (s.hover, s.pressed) = (true, true)).opacity,
        0.72
    );
    assert_eq!(of(ButtonStyle::Text, |s| s.disabled = true).opacity, 0.4);
    assert_eq!(of(ButtonStyle::Bare, |s| s.hover = true).opacity, 0.85);
}

#[test]
fn chips_swatches_days_and_segments() {
    let t = Theme::dark();
    let plain = of(ButtonStyle::ChoiceChip, |_| {});
    assert_eq!(
        (plain.fill, plain.text, plain.border.a),
        (t.surface_raised, t.text_secondary, 0.0)
    );
    let chosen = of(ButtonStyle::ChoiceChip, |s| s.selected = true);
    assert_eq!(
        (chosen.fill, chosen.text, chosen.border),
        (t.accent_soft, t.text_primary, t.accent)
    );
    assert_eq!(
        of(ButtonStyle::ChoiceChip, |s| s.hover = true).opacity,
        0.85
    );

    assert_eq!(of(ButtonStyle::Swatch, |_| {}).border.a, 0.0);
    assert_eq!(
        of(ButtonStyle::Swatch, |s| s.selected = true).border,
        t.text_primary
    );

    let day = |day, hover| of(ButtonStyle::Day, |s| (s.day, s.hover) = (day, hover));
    assert_eq!(day(DayKind::Normal, false).text, t.text_primary);
    assert_eq!(day(DayKind::Other, false).text, t.text_tertiary);
    assert_eq!(day(DayKind::Today, false).border, t.accent);
    assert_eq!(day(DayKind::Normal, true).fill, t.surface_pressed);
    let picked = day(DayKind::Selected, true);
    assert_eq!((picked.fill, picked.text), (t.accent, t.on_accent));

    assert_eq!(of(ButtonStyle::Segment, |_| {}).text, t.text_secondary);
    assert_eq!(
        of(ButtonStyle::Segment, |s| s.hover = true).text,
        t.text_primary
    );
    assert_eq!(
        of(ButtonStyle::Segment, |s| s.selected = true).text,
        t.text_primary
    );
}

#[test]
fn list_styles() {
    let t = Theme::dark();
    assert_eq!(of(ButtonStyle::ListChip, |_| {}).fill, t.surface_raised);
    assert_eq!(
        of(ButtonStyle::ListChip, |s| s.hover = true).fill,
        t.surface_pressed
    );
    // The selected look wins over hover, as the data trigger does.
    let chip = of(ButtonStyle::ListChip, |s| {
        (s.selected, s.hover) = (true, true)
    });
    assert_eq!((chip.fill, chip.border), (SOFT, STRONG));
    let drop = of(ButtonStyle::ListDropdown, |_| {});
    assert_eq!((drop.fill, drop.border), (t.surface_raised, t.stroke));
    assert_eq!(
        of(ButtonStyle::ListMenuItem, |s| s.selected = true).fill,
        SOFT
    );
    assert_eq!(
        of(ButtonStyle::ListMenuItem, |s| s.focused = true).fill,
        t.surface_pressed
    );
}

#[test]
fn round_check_and_priority_chip() {
    let t = Theme::dark();
    let mut check = RoundCheck::new(ActionId(1), false, "Done");
    assert_eq!(check.measure(Constraints::UNBOUNDED), Size::new(20.0, 20.0));
    assert_eq!(check.ring(false, &t), t.text_tertiary);
    assert_eq!(check.ring(true, &t), t.accent);
    check.set_checked(true);
    assert_eq!((check.ring(false, &t), check.mark), (t.accent, 1.0));

    let mut chip = PriorityChip::new("High");
    assert_eq!(chip.colors(&t), ("High", t.high_dot, t.high_bg));
    let wide = chip.measure(Constraints::UNBOUNDED);
    assert_eq!(wide, Size::new(31.0 + text_width("High", 12.0, true), 24.0));
    chip.set("Low");
    assert_eq!(chip.colors(&t), ("Low", t.low_dot, t.low_bg));
    chip.set("Medium");
    assert_eq!(chip.colors(&t), ("Medium", t.medium_dot, t.medium_bg));
}

fn click(host: &mut WidgetHost, down: (f32, f32), up: (f32, f32)) {
    let t = Theme::dark();
    let modifiers = Modifiers::default();
    host.handle_event(
        Event::MouseDown {
            button: MouseButton::Left,
            x: down.0,
            y: down.1,
            modifiers,
        },
        None,
        &t,
    );
    host.handle_event(
        Event::MouseUp {
            button: MouseButton::Left,
            x: up.0,
            y: up.1,
            modifiers,
        },
        None,
        &t,
    );
}

#[test]
fn a_click_counts_only_when_released_over_the_same_button() {
    let mut host = WidgetHost::new(Box::new(
        Button::new(ButtonStyle::Text, ActionId(7)).label("Add"),
    ));
    host.layout(Rect::from_xywh(0.0, 0.0, 80.0, 32.0));
    click(&mut host, (10.0, 10.0), (200.0, 10.0));
    assert!(host.take_clicked().is_empty());
    click(&mut host, (10.0, 10.0), (20.0, 10.0));
    assert_eq!(host.take_clicked(), [Clicked(ActionId(7))]);
    assert!(host.take_clicked().is_empty());
}

#[test]
fn every_style_paints() {
    use ButtonStyle as B;
    for style in [
        B::Icon,
        B::SmallIcon,
        B::Pill,
        B::PillPrimary,
        B::PrimaryRound,
        B::Text,
        B::PrimaryText,
        B::DangerText,
        B::Link,
        B::ChoiceChip,
        B::Swatch,
        B::Day,
        B::Segment,
        B::ListChip,
        B::ListDropdown,
        B::ListMenuItem,
    ] {
        let button = Button::new(style, ActionId(1))
            .colors(STRONG, SOFT)
            .label("Ab");
        let mut host = WidgetHost::new(Box::new(button));
        host.layout(Rect::from_xywh(4.0, 4.0, 60.0, 36.0));
        let mut surface = OffscreenSurface::new(72, 48).expect("a surface");
        let t = Theme::dark();
        surface
            .paint(96, |canvas| host.paint(canvas, &t))
            .expect("drawn");
        assert!(
            surface.pixels().chunks(4).any(|p| p[3] > 0),
            "{style:?} drew nothing"
        );
    }
}
