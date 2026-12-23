//! Reordering by dragging a task row or a list chip (`PanelView.Drag.cs`). The program captures the mouse itself; the
//! others slide aside, the source dims and a copy follows the pointer. Nothing is changed until the drop.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use ti_ui::graphics::Rect;

/// How far the pointer travels before a press becomes a drag.
pub const ROW_THRESHOLD: f32 = 6.0;
/// The system's 4 and 2 more, sideways only.
pub const CHIP_THRESHOLD: f32 = 6.0;
/// This close to the end of the list or the chip row, it scrolls (`EdgeScroll`).
pub const EDGE: f32 = 28.0;
/// How fast, in DIPs a second. C# moves 12 and 8 each time Windows reports the pointer.
pub const ROW_SPEED: f32 = 600.0;
pub const CHIP_SPEED: f32 = 400.0;

/// How far to scroll in this frame: back near `start`, on near `end`.
pub fn edge_scroll(at: f32, start: f32, end: f32, by: f32) -> f32 {
    if at < start + EDGE {
        -by
    } else if at > end - EDGE {
        by
    } else {
        0.0
    }
}

/// Where each chip is drawn: sideways shift and opacity.
pub type Shifts = Rc<RefCell<HashMap<i64, (f32, f32)>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Row(i64),
    Chip(i64),
}

/// A press that may become a drag, or a drag under way.
#[derive(Debug)]
pub struct Drag {
    pub what: What,
    /// Where the button went down, and where the pointer is now.
    pub from_point: (f32, f32),
    pub at: (f32, f32),
    /// The pointer moved far enough: the press is a drag now.
    pub started: bool,
    /// The ones it can go among, in order: the priority group, or every real list.
    pub ids: Vec<i64>,
    /// The source as it was picked up.
    pub source: Rect,
    /// Where it would land: 0 is first, `ids.len()` last. `None` is nowhere.
    pub slot: Option<usize>,
    /// The last frame, for scrolling at the same speed however many frames there are.
    pub last: Option<Instant>,
}

impl Drag {
    pub fn new(what: What, at: (f32, f32), source: Rect) -> Self {
        Self {
            what,
            from_point: at,
            at,
            started: false,
            ids: Vec::new(),
            source,
            slot: None,
            last: None,
        }
    }

    /// The seconds since the last frame; a long pause counts as a short one, so that nothing jumps.
    pub fn elapsed(&mut self, now: Instant) -> f32 {
        let last = self.last.replace(now).unwrap_or(now);
        now.saturating_duration_since(last).as_secs_f32().min(0.05)
    }

    pub fn id(&self) -> i64 {
        match self.what {
            What::Row(id) | What::Chip(id) => id,
        }
    }

    pub fn far_enough(&self, at: (f32, f32)) -> bool {
        let (dx, dy) = (at.0 - self.from_point.0, at.1 - self.from_point.1);
        match self.what {
            What::Row(_) => dx.hypot(dy) >= ROW_THRESHOLD,
            What::Chip(_) => dx.abs() >= CHIP_THRESHOLD,
        }
    }

    /// The place of the source among the others.
    pub fn from(&self) -> Option<usize> {
        self.ids.iter().position(|&i| i == self.id())
    }

    /// Where a drop would put it, when that changes anything.
    pub fn drop_slot(&self) -> Option<usize> {
        let (slot, from) = (self.slot?, self.from()?);
        (slot != from && slot != from + 1).then_some(slot)
    }
}

/// The slot under the pointer in a column: the upper half of a row puts it before, the lower half after. `rows` are
/// the group's rows as (top, height), `None` for one that is not on screen. Outside all of them there is no slot.
pub fn row_slot(rows: &[Option<(f32, f32)>], y: f32) -> Option<usize> {
    rows.iter().enumerate().find_map(|(i, row)| {
        let (top, height) = (*row)?;
        (y >= top && y < top + height).then(|| i + usize::from(y > top + height / 2.0))
    })
}

/// The slot under the pointer in the chip row: before the first chip whose middle is right of it.
pub fn chip_slot(chips: &[(f32, f32)], x: f32) -> usize {
    chips
        .iter()
        .position(|&(left, width)| x < left + width / 2.0)
        .unwrap_or(chips.len())
}

/// How far each of them moves to open the gap at `slot`. `items` are (start, size) along the line; those between move
/// by the source's size and the source goes to the gap.
pub fn shifts(items: &[Option<(f32, f32)>], from: usize, slot: usize) -> Vec<f32> {
    let mut out = vec![0.0; items.len()];
    let Some(&Some((start, size))) = items.get(from) else {
        return out;
    };
    if slot == from || slot == from + 1 {
        return out;
    }
    for (i, shift) in out.iter_mut().enumerate() {
        *shift = if slot > from && i > from && i < slot {
            -size
        } else if slot < from && i >= slot && i < from {
            size
        } else {
            0.0
        };
    }
    let boundary = match items.get(slot) {
        Some(Some((at, _))) => *at,
        _ => items
            .get(slot.wrapping_sub(1))
            .copied()
            .flatten()
            .map_or(start, |(at, size)| at + size),
    };
    out[from] = if slot > from {
        boundary - size
    } else {
        boundary
    } - start;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [Option<(f32, f32)>; 3] =
        [Some((0.0, 50.0)), Some((50.0, 60.0)), Some((110.0, 50.0))];

    #[test]
    fn half_a_row_decides_before_or_after() {
        assert_eq!(row_slot(&ROWS, 10.0), Some(0));
        assert_eq!(row_slot(&ROWS, 40.0), Some(1));
        assert_eq!(row_slot(&ROWS, 120.0), Some(2));
        assert_eq!(row_slot(&ROWS, 150.0), Some(3));
    }

    #[test]
    fn there_is_no_slot_outside_the_group() {
        assert_eq!(row_slot(&ROWS, -1.0), None);
        assert_eq!(row_slot(&ROWS, 400.0), None);
        assert_eq!(row_slot(&[None, None], 10.0), None);
    }

    #[test]
    fn the_others_make_room() {
        // The first row to the end: the two below move up by its height, it goes to the bottom.
        assert_eq!(shifts(&ROWS, 0, 3), [110.0, -50.0, -50.0]);
        // The last to the front.
        assert_eq!(shifts(&ROWS, 2, 0), [50.0, 50.0, -110.0]);
        // Next to itself nothing moves.
        assert_eq!(shifts(&ROWS, 1, 1), [0.0; 3]);
        assert_eq!(shifts(&ROWS, 1, 2), [0.0; 3]);
    }

    #[test]
    fn a_chip_goes_before_the_first_middle_past_the_pointer() {
        let chips = [(0.0, 40.0), (46.0, 80.0)];
        assert_eq!(chip_slot(&chips, 5.0), 0);
        assert_eq!(chip_slot(&chips, 30.0), 1);
        assert_eq!(chip_slot(&chips, 120.0), 2);
    }

    #[test]
    fn a_press_is_a_drag_after_six_units() {
        let row = Drag::new(What::Row(1), (10.0, 10.0), Rect::default());
        assert!(!row.far_enough((13.0, 14.0)));
        assert!(row.far_enough((10.0, 16.0)));
        let chip = Drag::new(What::Chip(1), (10.0, 10.0), Rect::default());
        assert!(!chip.far_enough((10.0, 40.0)));
        assert!(chip.far_enough((3.0, 10.0)));
    }

    #[test]
    fn dropping_next_to_itself_changes_nothing() {
        let mut drag = Drag::new(What::Row(2), (0.0, 0.0), Rect::default());
        drag.ids = vec![1, 2, 3];
        for (slot, expected) in [(0, Some(0)), (1, None), (2, None), (3, Some(3))] {
            drag.slot = Some(slot);
            assert_eq!(drag.drop_slot(), expected);
        }
        drag.slot = None;
        assert_eq!(drag.drop_slot(), None);
    }
}
