//! What [`PanelView`] does while something is dragged.

use std::time::{Duration, Instant};

use ti_bridge::Command;
use ti_ui::anim::Ease;
use ti_ui::graphics::{Canvas, Color, Rect, Transform2D};
use ti_ui::text::{TextStyle, measure_text};
use ti_ui::theme::Theme;
use ti_ui::widget::{Event, PaintCtx, ScrollRow, Widget};
use ti_ui::window::{MouseButton, WindowContext};

use super::PanelView;
use super::acts::Act;
use super::drag::{
    CHIP_SPEED, CHIP_THRESHOLD, Drag, ROW_SPEED, What, chip_slot, edge_scroll, row_slot, shifts,
};
use super::rows::RowMotion;
use super::switcher::colour;

const VK_ESCAPE: u32 = 0x1B;
const DIM: f32 = 0.2;
const ROW_SCALE: f32 = 1.03;
const CHIP_SCALE: f32 = 1.05;

impl PanelView {
    pub fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.started)
    }

    /// Whether the drag has nowhere to go, for the "no" pointer.
    pub fn drag_refused(&self) -> bool {
        self.drag
            .as_ref()
            .is_some_and(|d| d.started && d.slot.is_none())
    }

    /// Looks at an event before the widgets do. `Some` when the drag took it.
    pub(super) fn drag_event(
        &mut self,
        event: &Event,
        window: Option<&WindowContext>,
        theme: &Theme,
    ) -> Option<Vec<Act>> {
        match *event {
            Event::MouseDown {
                button: MouseButton::Left,
                x,
                y,
                ..
            } => {
                self.drag = self.pick_up(x, y);
                None
            }
            Event::MouseMove { x, y } => {
                let drag = self.drag.as_mut()?;
                if drag.started {
                    drag.at = (x, y);
                    self.follow();
                    return Some(Vec::new());
                }
                if !drag.far_enough((x, y)) {
                    return None;
                }
                drag.started = true;
                drag.at = (x, y);
                let what = drag.what;
                // Let go of the press without it counting as a click.
                let away = Event::MouseUp {
                    button: MouseButton::Left,
                    x: -10_000.0,
                    y: -10_000.0,
                    modifiers: Default::default(),
                };
                self.host.handle_event(away, window, theme);
                if let Some(window) = window {
                    window.set_capture();
                }
                match what {
                    What::Row(id) => Some(vec![Act::DragRow(id)]),
                    What::Chip(_) => {
                        let ids = self.real_chips();
                        self.drag_group(ids);
                        // The other chips slide: frames are needed.
                        Some(vec![Act::Animate])
                    }
                }
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                let drag = self.drag.take()?;
                if !drag.started {
                    return None;
                }
                self.settle_drag();
                if let Some(window) = window {
                    window.release_capture();
                }
                let slot = drag.drop_slot().map(|s| s as i32);
                Some(match (slot, drag.what) {
                    (Some(slot), What::Row(id)) => {
                        vec![Act::send(&Command::MoveTask { id, slot })]
                    }
                    (Some(slot), What::Chip(id)) => {
                        vec![Act::send(&Command::MoveListTo { id, slot })]
                    }
                    (None, _) => Vec::new(),
                })
            }
            Event::KeyDown { vk: VK_ESCAPE, .. } if self.dragging() => {
                self.cancel_drag();
                if let Some(window) = window {
                    window.release_capture();
                }
                Some(Vec::new())
            }
            // Nothing else reaches the widgets while something hangs on the pointer.
            _ if self.dragging() => Some(Vec::new()),
            _ => None,
        }
    }

    /// The press at this point can become a drag when it is on the body of an open task, or on a list's chip.
    fn pick_up(&mut self, x: f32, y: f32) -> Option<Drag> {
        if self.root().cards.open() {
            return None;
        }
        let hit = self.host.root().hit_test(x, y)?;
        let chip = self
            .data
            .chips
            .iter()
            .find(|c| !c.built_in && self.chip_ids.get(&c.id) == Some(&hit))
            .map(|c| c.id);
        if let Some(id) = chip {
            let bounds = self.node(hit)?;
            return Some(Drag::new(What::Chip(id), (x, y), bounds));
        }
        if !self.data.scope.can_reorder || self.data.search.on {
            return None;
        }
        let open: Vec<i64> = self
            .data
            .rows
            .iter()
            .filter(|r| !r.done && r.edit.is_none())
            .map(|r| r.id)
            .collect();
        for id in open {
            let Some(row) = self.task_row(id) else {
                continue;
            };
            if row.id() == hit {
                let bounds = row.bounds();
                return Some(Drag::new(What::Row(id), (x, y), bounds));
            }
        }
        None
    }

    /// Where a widget is, as a screen reader is told.
    fn node(&self, id: ti_ui::widget::WidgetId) -> Option<Rect> {
        let mut nodes = Vec::new();
        self.host.root().access(&mut nodes);
        nodes.iter().find(|n| n.id == id).map(|n| n.bounds)
    }

    fn real_chips(&self) -> Vec<i64> {
        self.data
            .chips
            .iter()
            .filter(|c| !c.built_in)
            .map(|c| c.id)
            .collect()
    }

    /// The ids the dragged one can go among, as the brain has them.
    pub fn drag_group(&mut self, ids: Vec<i64>) {
        let Some(drag) = self.drag.as_mut().filter(|d| d.started) else {
            return;
        };
        if ids.len() < 2 || !ids.contains(&drag.id()) {
            self.cancel_drag();
            return;
        }
        drag.ids = ids;
        self.follow();
    }

    pub fn cancel_drag(&mut self) {
        if self.drag.take().is_some_and(|d| d.started) {
            self.settle_drag();
        }
    }

    /// Everything goes back to where it belongs.
    fn settle_drag(&mut self) {
        let moving = &self.moving;
        self.motions
            .borrow_mut()
            .retain(|id, _| moving.contains_key(id));
        self.chip_shifts.borrow_mut().clear();
        self.slides = ti_ui::anim::Animator::new();
        self.slide_ids.clear();
    }

    /// (start, size) of each of the drag's group along its line, where it rests.
    fn places(&mut self, drag_what: What, ids: &[i64]) -> Vec<Option<(f32, f32)>> {
        match drag_what {
            What::Row(_) => ids
                .iter()
                .map(|&id| {
                    let list = &mut self.root().list.list;
                    list.row_bounds(id).map(|b| (b.top, b.height()))
                })
                .collect(),
            What::Chip(_) => ids
                .iter()
                .map(|id| {
                    let bounds = self.chip_ids.get(id).and_then(|&w| self.node(w));
                    bounds.map(|b| (b.left, b.width()))
                })
                .collect(),
        }
    }

    /// Works out the slot under the pointer and where the others go.
    fn follow(&mut self) {
        let Some(drag) = self.drag.as_ref().filter(|d| !d.ids.is_empty()) else {
            return;
        };
        let (what, at, ids, from, old) =
            (drag.what, drag.at, drag.ids.clone(), drag.from(), drag.slot);
        let places = self.places(what, &ids);
        let slot = match what {
            What::Row(_) => {
                let list = self.root().list.bounds();
                let inside = at.0 >= list.left && at.0 < list.right;
                if inside {
                    row_slot(&places, at.1)
                } else {
                    None
                }
            }
            What::Chip(_) => {
                let row = self.root().switcher.bounds();
                let inside = at.1 >= row.top - CHIP_THRESHOLD && at.1 < row.bottom + CHIP_THRESHOLD;
                let chips: Vec<(f32, f32)> = places.iter().copied().flatten().collect();
                inside.then(|| chip_slot(&chips, at.0))
            }
        };
        if let Some(drag) = self.drag.as_mut() {
            drag.slot = slot;
        }
        if slot == old && !self.slide_ids.is_empty() {
            return;
        }
        let Some(from) = from else {
            return;
        };
        let to = shifts(&places, from, slot.unwrap_or(from));
        let now = Instant::now();
        let time = if self.timing.reduced {
            Duration::ZERO
        } else {
            self.timing.fast
        };
        for (i, to) in to.into_iter().enumerate() {
            self.slides
                .to(i as u32, f64::from(to), time, Ease::Decelerate, now);
        }
        self.slide_ids.clone_from(&ids);
        self.place_slides();
    }

    /// Puts the rows or chips where their slide is now.
    fn place_slides(&mut self) {
        let Some(drag) = self.drag.as_ref().filter(|d| d.started) else {
            return;
        };
        let (what, dragged) = (drag.what, drag.id());
        for (i, &id) in self.slide_ids.iter().enumerate() {
            let shift = self.slides.value(i as u32) as f32;
            let alpha = if id == dragged { DIM } else { 1.0 };
            match what {
                What::Row(_) => {
                    let motion = RowMotion {
                        alpha,
                        dy: shift,
                        ..RowMotion::default()
                    };
                    self.motions.borrow_mut().insert(id, motion);
                }
                What::Chip(_) => {
                    self.chip_shifts.borrow_mut().insert(id, (shift, alpha));
                }
            }
        }
    }

    /// One frame of a drag: the slides move on, and the list scrolls while the pointer is near its end.
    pub(super) fn tick_drag(&mut self, now: Instant) {
        if !self.dragging() {
            return;
        }
        self.slides.tick(now);
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let elapsed = drag.elapsed(now);
        let (what, at, over) = (drag.what, drag.at, drag.slot.is_some());
        let moved = match what {
            What::Row(_) => {
                let list = self.root().list.bounds();
                let step = edge_scroll(at.1, list.top, list.bottom, ROW_SPEED * elapsed);
                let view = &mut self.root().list.list;
                let to = view.offset() + step;
                step != 0.0 && view.scroll_to(to)
            }
            // The drop-down has no strip to scroll.
            What::Chip(_) => over && self.scroll_chips(at.0, CHIP_SPEED * elapsed),
        };
        if moved {
            let whole = self.host.root().bounds();
            self.host.layout(whole);
            if let Some(drag) = self.drag.as_mut() {
                // Others are under the pointer now: look again.
                drag.slot = None;
            }
            self.slide_ids.clear();
            self.follow();
        }
        self.place_slides();
    }

    /// Scrolls the chip row while the pointer is near one of its ends; whether it moved.
    fn scroll_chips(&mut self, x: f32, by: f32) -> bool {
        let strip = self
            .root()
            .switcher
            .as_any_mut()
            .downcast_mut::<ScrollRow>();
        let Some(strip) = strip else {
            return false;
        };
        let (bounds, before) = (strip.bounds(), strip.scroll_x());
        strip.set_scroll_x(before + edge_scroll(x, bounds.left, bounds.right, by));
        strip.scroll_x() != before
    }

    /// The copy that follows the pointer.
    pub(super) fn paint_drag(&mut self, canvas: &mut Canvas<'_>, theme: &Theme) {
        let Some(drag) = self.drag.as_ref().filter(|d| d.started) else {
            return;
        };
        let (what, source) = (drag.what, drag.source);
        let grab = (
            drag.from_point.0 - source.left,
            drag.from_point.1 - source.top,
        );
        let (left, top) = (drag.at.0 - grab.0, drag.at.1 - grab.1 - 3.0);
        let scale = match what {
            What::Row(_) => ROW_SCALE,
            What::Chip(_) => CHIP_SCALE,
        };
        let radius = match what {
            What::Row(_) => 12.0,
            What::Chip(_) => source.height() / 2.0,
        };
        // Grows around the point that was grabbed.
        let place = Transform2D::translate(-drag.from_point.0, -drag.from_point.1)
            .then(Transform2D::scale(scale, scale))
            .then(Transform2D::translate(left + grab.0, top + grab.1));
        let back = Rect::from_xywh(
            drag.from_point.0 - grab.0,
            drag.from_point.1 - grab.1,
            source.width(),
            source.height(),
        );
        let surface = |canvas: &mut Canvas<'_>| {
            let shadow =
                Rect::from_xywh(back.left + 3.0, back.top + 4.0, back.width(), back.height());
            canvas.fill_rounded_rect(shadow, radius, Color::new(0.0, 0.0, 0.0, 0.28));
            canvas.fill_rounded_rect(back, radius, theme.stroke);
            let inside = Rect::new(
                back.left + 1.0,
                back.top + 1.0,
                back.right - 1.0,
                back.bottom - 1.0,
            );
            canvas.fill_rounded_rect(inside, radius - 1.0, theme.surface);
        };
        canvas.with_transform(place, surface);
        match what {
            What::Row(id) => {
                // Painted as it rests, not dimmed.
                let motion = self.motions.borrow_mut().remove(&id);
                if let Some(row) = self.task_row(id) {
                    let now_at = row.bounds();
                    let place =
                        Transform2D::translate(back.left - now_at.left, back.top - now_at.top)
                            .then(place);
                    canvas.with_transform(place, |canvas| {
                        row.paint(&mut PaintCtx {
                            canvas,
                            theme,
                            focused: None,
                            hovered: None,
                            window_focused: true,
                            keyboard: false,
                            disabled: false,
                        });
                    });
                }
                if let Some(motion) = motion {
                    self.motions.borrow_mut().insert(id, motion);
                }
            }
            What::Chip(id) => {
                let Some(chip) = self.data.chips.iter().find(|c| c.id == id) else {
                    return;
                };
                let style = TextStyle::body(12.0, theme.text_primary)
                    .with_vertical_center(true)
                    .with_ellipsis(false);
                let count = TextStyle::body(12.0, theme.text_secondary)
                    .with_vertical_center(true)
                    .with_ellipsis(false);
                canvas.with_transform(place, |canvas| {
                    let middle = back.top + back.height() / 2.0;
                    canvas.fill_ellipse(back.left + 15.0, middle, 3.0, 3.0, colour(&chip.color));
                    let width = measure_text(&chip.name, 400.0, 30.0, &style).width.ceil();
                    let at =
                        Rect::from_xywh(back.left + 24.0, back.top, width + 2.0, back.height());
                    canvas.draw_text(&chip.name, at, &style);
                    let at = Rect::new(at.right + 3.0, back.top, back.right, back.bottom);
                    canvas.draw_text(&chip.count.to_string(), at, &count);
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ti_bridge::{Panel, Row, Scope};

    use super::*;

    fn panel(ids: &[i64]) -> Panel {
        Panel {
            filter: "Active".into(),
            scope: Scope {
                list_id: 0,
                can_reorder: true,
            },
            rows: ids
                .iter()
                .map(|&id| Row {
                    id,
                    title: format!("Task {id}"),
                    priority: "Medium".into(),
                    ..Row::default()
                })
                .collect(),
            ..Panel::default()
        }
    }

    /// A panel with two rows, the first of them being dragged downwards.
    fn dragged() -> (PanelView, Theme) {
        let theme = Theme::dark();
        let mut view = PanelView::new();
        view.set_motion(true, Duration::ZERO, Duration::ZERO);
        view.update(panel(&[1, 2]), &theme);
        view.layout(550.0);
        let row = view.task_row(1).expect("a row").bounds();
        let (x, y) = (row.left + 100.0, row.top + 8.0);
        let down = Event::MouseDown {
            button: MouseButton::Left,
            x,
            y,
            modifiers: Default::default(),
        };
        assert!(view.event(down, None, &theme).1.is_empty());
        // Into the lower half of the second row.
        let moved = Event::MouseMove { x, y: y + 90.0 };
        let acts = view.event(moved, None, &theme).1;
        assert_eq!(acts, vec![Act::DragRow(1)]);
        view.drag_group(vec![1, 2]);
        assert!(view.dragging());
        (view, theme)
    }

    fn release(view: &mut PanelView, theme: &Theme) -> Vec<Act> {
        let up = Event::MouseUp {
            button: MouseButton::Left,
            x: 0.0,
            y: 0.0,
            modifiers: Default::default(),
        };
        view.event(up, None, theme).1
    }

    #[test]
    fn a_drop_moves_the_task() {
        let (mut view, theme) = dragged();
        assert_eq!(
            release(&mut view, &theme),
            vec![Act::send(&Command::MoveTask { id: 1, slot: 2 })]
        );
        assert!(!view.dragging());
        assert!(view.motions.borrow().is_empty());
    }

    #[test]
    fn escape_cancels_cleanly() {
        let (mut view, theme) = dragged();
        let escape = Event::KeyDown {
            vk: VK_ESCAPE,
            modifiers: Default::default(),
        };
        assert!(view.event(escape, None, &theme).1.is_empty());
        assert!(!view.dragging());
        assert!(view.motions.borrow().is_empty());
        assert!(release(&mut view, &theme).is_empty());
    }

    #[test]
    fn other_rows_arriving_cancel_it_and_the_same_rows_do_not() {
        let (mut view, theme) = dragged();
        view.update(panel(&[1, 2]), &theme);
        assert!(view.dragging());
        view.update(panel(&[1, 2, 3]), &theme);
        assert!(!view.dragging());
        assert!(view.motions.borrow().is_empty());
    }

    #[test]
    fn the_chip_row_scrolls_at_its_end_and_as_fast_with_few_frames() {
        let chip = |id: i64| ti_bridge::Chip {
            id,
            name: format!("A list with number {id}"),
            color: "#4DA3FF".into(),
            ..Default::default()
        };
        // How far it scrolled in half a second.
        let run = |frames: u32| {
            let theme = Theme::dark();
            let mut view = PanelView::new();
            view.set_motion(true, Duration::ZERO, Duration::ZERO);
            let mut data = panel(&[1]);
            data.chips = (1..=12).map(chip).collect();
            view.update(data, &theme);
            view.layout(550.0);
            let first = view.chip_ids[&1];
            let at = view.node(first).expect("a chip");
            let (x, y) = (at.left + 10.0, at.top + 10.0);
            let down = Event::MouseDown {
                button: MouseButton::Left,
                x,
                y,
                modifiers: Default::default(),
            };
            view.event(down, None, &theme);
            let end = view.root().switcher.bounds().right - 5.0;
            view.event(Event::MouseMove { x: end, y }, None, &theme);
            assert!(view.dragging());
            let start = Instant::now();
            for i in 0..=frames {
                view.tick_drag(start + Duration::from_millis(500) * i / frames);
            }
            assert!(view.drag.as_ref().is_some_and(|d| d.slot > Some(1)));
            let strip = view.root().switcher.as_any_mut();
            strip
                .downcast_mut::<ScrollRow>()
                .expect("the strip")
                .scroll_x()
        };
        let (many, few) = (run(50), run(12));
        assert!((many - 200.0).abs() < 1.0, "{many}");
        assert!((many - few).abs() < 1.0, "{many} {few}");
    }

    #[test]
    fn a_group_of_one_cannot_be_dragged() {
        let (mut view, _) = dragged();
        view.drag_group(vec![1]);
        assert!(!view.dragging());
    }
}
