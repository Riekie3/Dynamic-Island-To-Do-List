//! Where a pop-up goes: by its anchor, turned to the other side when there is no room, always on the monitor.

use ti_win::PixelRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Under the anchor, left edges together, `gap` apart (drop-down, calendar).
    Below { gap: i32 },
    /// Over the anchor (`Placement="Top"`).
    Above { gap: i32 },
    /// A context menu at the pointer: the anchor is the point.
    Point,
    /// A tooltip: under the pointer, past its picture.
    Tooltip { cursor: i32 },
}

/// The top-left corner for a pop-up of `size` in the work area `work`; all in screen pixels.
pub fn place(anchor: PixelRect, size: (i32, i32), work: PixelRect, side: Side) -> (i32, i32) {
    let (w, h) = size;
    let fits_below = |top: i32| top + h <= work.bottom();
    let fits_above = |top: i32| top >= work.top;
    let (mut x, y) = match side {
        Side::Below { gap } => {
            let below = anchor.bottom() + gap;
            let above = anchor.top - gap - h;
            let y = if fits_below(below) || !fits_above(above) {
                below
            } else {
                above
            };
            (anchor.left, y)
        }
        Side::Above { gap } => {
            let above = anchor.top - gap - h;
            let below = anchor.bottom() + gap;
            let y = if fits_above(above) || !fits_below(below) {
                above
            } else {
                below
            };
            (anchor.left, y)
        }
        Side::Point => {
            let x = if anchor.left + w > work.right() {
                anchor.left - w
            } else {
                anchor.left
            };
            let y = if fits_below(anchor.top) {
                anchor.top
            } else {
                anchor.top - h
            };
            (x, y)
        }
        Side::Tooltip { cursor } => {
            let below = anchor.top + cursor;
            let y = if fits_below(below) {
                below
            } else {
                anchor.top - h
            };
            (anchor.left, y)
        }
    };
    x = x.min(work.right() - w).max(work.left);
    (x, y.min(work.bottom() - h).max(work.top))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A second monitor left of the first: negative positions.
    const WORK: PixelRect = PixelRect::new(-1920, 0, 1920, 1040);
    const SIZE: (i32, i32) = (200, 300);

    fn anchor(x: i32, y: i32) -> PixelRect {
        PixelRect::new(x, y, 100, 30)
    }

    #[test]
    fn below_flips_up_at_the_bottom_and_stays_inside_sideways() {
        let side = Side::Below { gap: 4 };
        assert_eq!(place(anchor(-1000, 100), SIZE, WORK, side), (-1000, 134));
        assert_eq!(place(anchor(-1000, 900), SIZE, WORK, side), (-1000, 596));
        assert_eq!(place(anchor(-50, 100), SIZE, WORK, side), (-200, 134));
        assert_eq!(place(anchor(-1990, 100), SIZE, WORK, side), (-1920, 134));
    }

    #[test]
    fn above_flips_down_at_the_top() {
        let side = Side::Above { gap: 4 };
        assert_eq!(place(anchor(-1000, 900), SIZE, WORK, side), (-1000, 596));
        assert_eq!(place(anchor(-1000, 10), SIZE, WORK, side), (-1000, 44));
    }

    #[test]
    fn a_menu_turns_at_the_right_and_bottom_edges() {
        let point = |x, y| place(PixelRect::new(x, y, 0, 0), SIZE, WORK, Side::Point);
        assert_eq!(point(-1000, 100), (-1000, 100));
        assert_eq!(point(-10, 100), (-210, 100));
        assert_eq!(point(-1000, 1000), (-1000, 700));
        assert_eq!(point(-10, 1000), (-210, 700));
        assert_eq!(point(-1920, 0), (-1920, 0));
    }

    #[test]
    fn a_tooltip_goes_over_the_pointer_at_the_bottom() {
        let tip = |y| {
            place(
                PixelRect::new(-1000, y, 0, 0),
                (80, 24),
                WORK,
                Side::Tooltip { cursor: 20 },
            )
        };
        assert_eq!(tip(100), (-1000, 120));
        assert_eq!(tip(1030), (-1000, 1006));
    }

    #[test]
    fn a_pop_up_larger_than_the_room_starts_at_its_corner() {
        let got = place(
            anchor(-1000, 500),
            (3000, 2000),
            WORK,
            Side::Below { gap: 4 },
        );
        assert_eq!(got, (-1920, 0));
    }
}
