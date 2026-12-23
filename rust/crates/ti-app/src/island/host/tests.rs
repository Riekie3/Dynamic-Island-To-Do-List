//! The numbers here are worked out by hand from `IslandHost.cs`.

use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: {actual}, expected {expected}"
    );
}

fn look(l: Look) -> [f64; 12] {
    [
        l.w,
        l.h,
        l.r,
        l.cx,
        l.body,
        l.panel_body,
        l.gloss,
        l.outline,
        l.glow,
        l.face,
        l.info,
        l.panel,
    ]
}

fn same(actual: Look, expected: [f64; 12]) {
    for (i, (a, e)) in look(actual).iter().zip(expected).enumerate() {
        close(*a, e, &format!("field {i}"));
    }
}

#[test]
fn the_end_of_each_state_at_the_top_edge() {
    let h = IslandHost::new();
    let mini = [
        96.0, 25.6, 7.68, 226.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0,
    ];
    same(h.target(IslandState::Mini, 120.0, 32.0), mini);
    same(h.target(IslandState::Reaction, 120.0, 32.0), mini);
    same(
        h.target(IslandState::Info, 300.0, 44.0),
        [
            240.0, 35.2, 10.56, 226.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0,
        ],
    );
    same(
        h.target(IslandState::Panel, 420.0, 560.0),
        [
            420.0, 560.0, 24.0, 226.0, 0.0, 0.94, 0.0, 0.4, 0.0, 0.0, 0.0, 1.0,
        ],
    );
}

#[test]
fn the_edge_decides_the_corner_and_the_centre() {
    let mut h = IslandHost::new();
    let at = |h: &IslandHost| {
        let l = h.target(IslandState::Mini, 120.0, 32.0);
        (l.r, l.cx)
    };
    for (edge, bottom, r, cx) in [
        (IslandEdge::Top, false, 7.68, 226.0),
        (IslandEdge::Top, true, 12.8, 226.0),
        (IslandEdge::Bottom, true, 7.68, 226.0),
        (IslandEdge::Bottom, false, 12.8, 226.0),
        (IslandEdge::Left, false, 12.8, 48.0),
        (IslandEdge::Right, false, 12.8, 404.0),
        (IslandEdge::None, false, 12.8, 226.0),
    ] {
        h.set_edge(edge);
        h.set_bottom_anchored(bottom);
        close(at(&h).0, r, &format!("radius {edge:?} {bottom}"));
        close(at(&h).1, cx, &format!("centre {edge:?} {bottom}"));
    }
}

#[test]
fn without_the_mascot_there_is_no_gloss_or_glow() {
    let mut h = IslandHost::new();
    h.set_mascot_look(false);
    same(
        h.look(),
        [
            96.0, 25.6, 7.68, 226.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,
        ],
    );
    close(
        h.target(IslandState::Panel, 420.0, 560.0).outline,
        1.0,
        "outline",
    );
}

#[test]
fn a_quarter_half_and_three_quarters_of_the_way_to_the_panel() {
    let mut h = IslandHost::new();
    let start = Instant::now();
    h.animate_to(
        IslandState::Panel,
        420.0,
        560.0,
        ms(1000),
        Ease::Linear,
        start,
    );
    assert!(!h.tick(start + ms(250)));
    // Colours are at half already; the face is nearly gone and the panel not yet there.
    same(
        h.look(),
        [
            177.0,
            159.2,
            11.76,
            226.0,
            0.5,
            0.47,
            0.5,
            0.85,
            0.5,
            1.0 - 0.25 / 0.3,
            0.0,
            0.0,
        ],
    );
    h.tick(start + ms(500));
    same(
        h.look(),
        [
            258.0,
            292.8,
            15.84,
            226.0,
            0.0,
            0.94,
            0.0,
            0.7,
            0.0,
            0.0,
            0.0,
            0.15 / 0.65,
        ],
    );
    h.tick(start + ms(750));
    same(
        h.look(),
        [
            339.0,
            426.4,
            19.92,
            226.0,
            0.0,
            0.94,
            0.0,
            0.55,
            0.0,
            0.0,
            0.0,
            0.4 / 0.65,
        ],
    );
    assert!(h.tick(start + ms(1000)));
    assert!(!h.is_animating() && !h.needs_frames());
}

#[test]
fn on_the_way_back_the_colours_wait_for_the_second_half() {
    let mut h = IslandHost::new();
    let start = Instant::now();
    h.animate_to(
        IslandState::Panel,
        420.0,
        560.0,
        Duration::ZERO,
        Ease::Linear,
        start,
    );
    h.animate_to(
        IslandState::Mini,
        120.0,
        32.0,
        ms(1000),
        Ease::Linear,
        start,
    );
    h.tick(start + ms(250));
    close(h.look().panel_body, 0.94, "panel body");
    close(h.look().body, 0.0, "body");
    h.tick(start + ms(750));
    close(h.look().panel_body, 0.47, "panel body");
    close(h.look().body, 0.5, "body");
}

#[test]
fn a_new_move_starts_where_the_old_one_is_and_only_the_new_one_ends() {
    let mut h = IslandHost::new();
    let start = Instant::now();
    h.animate_to(
        IslandState::Panel,
        420.0,
        560.0,
        ms(100),
        Ease::Linear,
        start,
    );
    h.tick(start + ms(50));
    let middle = h.look();
    h.animate_to(
        IslandState::Mini,
        120.0,
        32.0,
        ms(100),
        Ease::Linear,
        start + ms(50),
    );
    assert_eq!(h.look(), middle);
    assert!(!h.tick(start + ms(120)), "the first move is gone");
    assert!(h.tick(start + ms(150)));
    close(h.look().w, 96.0, "width");
}

#[test]
fn the_flat_side_sticks_out_of_the_window() {
    let mut h = IslandHost::new();
    let (shape, radius) = h.shape();
    assert!((shape.top + radius).abs() < 1e-4 && (shape.height() - 25.6 - radius).abs() < 1e-4);
    h.set_edge(IslandEdge::Right);
    let (shape, radius) = h.shape();
    assert!((shape.right - 452.0 - radius).abs() < 1e-4);
    assert_eq!(shape.top, 0.0);
}

#[test]
fn the_pulse_ends_and_the_alert_border_stays() {
    let mut h = IslandHost::new();
    let start = Instant::now();
    h.pulse(ms(600), 2, start);
    h.start_alert_border(true, start);
    h.tick(start + ms(450));
    close(h.alert_border_opacity(), 0.12, "alert at the turn");
    h.tick(start + ms(1200));
    assert!(h.pulse.is_none() && h.has_alert_border() && h.needs_frames());
    h.stop_alert_border();
    assert!(!h.needs_frames());
}

#[test]
fn every_state_draws_and_is_clear_outside_the_island() {
    let theme = Theme::dark();
    let mut surface = ti_ui::graphics::OffscreenSurface::new(452, 640).unwrap();
    let mut h = IslandHost::new();
    h.set_host_height(640.0);
    let now = Instant::now();
    h.animate_to(
        IslandState::Panel,
        420.0,
        560.0,
        Duration::ZERO,
        Ease::Linear,
        now,
    );
    h.show_shadow(true, Duration::ZERO, now);
    h.tick(now);
    h.pulse(ms(600), 1, now);
    h.start_alert_border(false, now);
    let mut seen = None;
    surface
        .paint(96, |c| {
            h.draw(c, &theme, |_, parts| seen = Some(parts.panel), |_, _| {})
        })
        .unwrap();
    assert_eq!(seen, Some(1.0));
    let alpha = |x: usize, y: usize| surface.pixels()[(y * 452 + x) * 4 + 3];
    assert!(alpha(226, 300) >= 0xEF, "the panel: {}", alpha(226, 300));
    assert!(alpha(226, 575) > 0, "the shadow below");
    assert_eq!(alpha(1, 630), 0, "far from the panel");
}
