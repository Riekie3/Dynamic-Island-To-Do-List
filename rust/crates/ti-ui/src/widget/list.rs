//! The task list: of hundreds of rows only those in view (and a couple around them) exist. Heights are measured as
//! rows are built and guessed until then; the first visible row stays where it is when something above changes.

use std::any::Any;
use std::collections::HashMap;
use std::hash::Hash;

use crate::access::AccessNode;
use crate::graphics::Rect;
use crate::window::CursorKind;

use super::scroll::{Bar, BarHit, Span};
use super::{
    Constraints, Event, EventCtx, EventResponse, FocusStop, PaintCtx, SCROLL_GUTTER, Size, Widget,
    WidgetId,
};

/// Rows built beyond each end of the view, so Tab and a small scroll find them ready.
const SPARE: usize = 2;
const NOTCH: f32 = 48.0;
/// The room assumed when the list is measured without a height limit.
const UNLIMITED: f32 = 600.0;

/// Where the rows come from.
pub trait RowSource<K> {
    fn keys(&self) -> &[K];
    fn build(&mut self, key: K) -> Box<dyn Widget>;
}

pub struct VirtualList<K: Copy + Eq + Hash, S: RowSource<K>> {
    id: WidgetId,
    source: S,
    /// The keys of the last layout.
    keys: Vec<K>,
    heights: HashMap<K, f32>,
    estimate: f32,
    rows: HashMap<K, Box<dyn Widget>>,
    bounds: Rect,
    offset: f32,
    /// The first visible row and how far above the view it starts.
    anchor: Option<(K, f32)>,
    /// Scrolled to the very end: stays there while rows get their real heights.
    at_end: bool,
    /// The row with the keyboard focus and the row being edited are kept when they leave the view.
    focused_row: Option<K>,
    pinned: Option<K>,
    bar: Bar,
}

impl<K: Copy + Eq + Hash, S: RowSource<K>> VirtualList<K, S> {
    pub fn new(source: S, estimate: f32) -> Self {
        Self {
            id: WidgetId::next(),
            source,
            keys: Vec::new(),
            heights: HashMap::new(),
            estimate: estimate.max(1.0),
            rows: HashMap::new(),
            bounds: Rect::default(),
            offset: 0.0,
            anchor: None,
            at_end: false,
            focused_row: None,
            pinned: None,
            bar: Bar::default(),
        }
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    /// After changing what the source gives, lay the window out again.
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn row_mut(&mut self, key: K) -> Option<&mut Box<dyn Widget>> {
        self.rows.get_mut(&key)
    }

    /// Throws the row away, so the next layout builds it again.
    pub fn rebuild(&mut self, key: K) {
        self.rows.remove(&key);
    }

    /// Keeps a row alive wherever it is (an open edit form).
    pub fn pin(&mut self, key: Option<K>) {
        self.pinned = key;
    }

    pub fn built(&self) -> usize {
        self.rows.len()
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// The first row in view.
    pub fn first_visible(&self) -> Option<K> {
        self.anchor.map(|(key, _)| key)
    }

    /// Where a row is now, in the window.
    pub fn row_bounds(&self, key: K) -> Option<Rect> {
        self.rows.get(&key).map(|row| row.bounds())
    }

    fn height(&self, key: K) -> f32 {
        self.heights.get(&key).copied().unwrap_or(self.estimate)
    }

    fn top_of(&self, index: usize) -> f32 {
        self.keys[..index].iter().map(|&k| self.height(k)).sum()
    }

    fn content(&self) -> f32 {
        self.top_of(self.keys.len())
    }

    fn max_offset(&self) -> f32 {
        (self.content() - self.bounds.height()).max(0.0)
    }

    fn row_width(&self) -> f32 {
        (self.bounds.width() - SCROLL_GUTTER).max(0.0)
    }

    fn span(&self) -> Span {
        Span {
            bounds: self.bounds,
            content: self.content(),
            offset: self.offset,
        }
    }

    /// The first row of the view and the offset into it.
    fn anchor_at(&self, offset: f32) -> Option<(K, f32)> {
        let mut top = 0.0;
        for &key in &self.keys {
            let height = self.height(key);
            if top + height > offset + 0.001 {
                return Some((key, offset - top));
            }
            top += height;
        }
        None
    }

    /// Takes the source's keys; an anchor row that is gone hands over to the next one that stayed.
    fn take_keys(&mut self) {
        let old = std::mem::replace(&mut self.keys, self.source.keys().to_vec());
        if let Some((key, _)) = self.anchor
            && !self.keys.contains(&key)
        {
            let next = old
                .iter()
                .skip_while(|&&k| k != key)
                .find(|k| self.keys.contains(k));
            self.anchor = next.map(|&k| (k, 0.0));
        }
        let keys = &self.keys;
        self.rows.retain(|k, _| keys.contains(k));
        self.heights.retain(|k, _| keys.contains(k));
    }

    fn measure_row(&mut self, key: K) {
        if !self.rows.contains_key(&key) {
            let row = self.source.build(key);
            self.rows.insert(key, row);
        }
        let width = self.row_width();
        if let Some(row) = self.rows.get_mut(&key) {
            let size = row.measure(Constraints {
                min_width: width,
                min_height: 0.0,
                max_width: width,
                max_height: f32::INFINITY,
            });
            self.heights.insert(key, size.height);
        }
    }

    /// The indexes of the rows to have, for the offset as it is.
    fn wanted(&self) -> std::ops::Range<usize> {
        let (start, end) = (self.offset, self.offset + self.bounds.height());
        let mut top = 0.0;
        let mut first = None;
        let mut last = 0;
        for (i, &key) in self.keys.iter().enumerate() {
            let bottom = top + self.height(key);
            if bottom > start + 0.001 && top < end {
                first.get_or_insert(i);
                last = i + 1;
            }
            if top >= end {
                break;
            }
            top = bottom;
        }
        let first = first.unwrap_or(0);
        first.saturating_sub(SPARE)..(last + SPARE).min(self.keys.len())
    }

    /// Builds what the view needs, settles the offset and puts the rows in place.
    fn settle(&mut self) {
        // Real heights move rows, which can bring others into view: a few rounds settle it.
        for _ in 0..6 {
            self.offset = if self.at_end {
                self.max_offset()
            } else if let Some((key, into)) = self.anchor
                && let Some(i) = self.keys.iter().position(|&k| k == key)
            {
                self.top_of(i) + into.min(self.height(key))
            } else {
                self.offset
            }
            .clamp(0.0, self.max_offset());
            let mut fresh = false;
            for i in self.wanted() {
                let key = self.keys[i];
                fresh |= !self.rows.contains_key(&key);
                self.measure_row(key);
            }
            if !fresh {
                break;
            }
        }
        let wanted = self.wanted();
        let kept = [self.focused_row, self.pinned];
        let keys = &self.keys;
        self.rows
            .retain(|key, _| kept.contains(&Some(*key)) || keys[wanted.clone()].contains(key));
        for key in kept.into_iter().flatten() {
            if self.keys.contains(&key) {
                self.measure_row(key);
            }
        }
        self.offset = self.offset.clamp(0.0, self.max_offset());
        self.anchor = self.anchor_at(self.offset);
        self.place();
    }

    fn place(&mut self) {
        let (left, width) = (self.bounds.left, self.row_width());
        let mut top = self.bounds.top - self.offset;
        for &key in &self.keys {
            let height = self.heights.get(&key).copied().unwrap_or(self.estimate);
            if let Some(row) = self.rows.get_mut(&key) {
                row.arrange(Rect::from_xywh(left, top, width, height));
            }
            top += height;
        }
    }

    /// The user scrolled: true when the view moved.
    pub fn scroll_to(&mut self, offset: f32) -> bool {
        let before = self.offset;
        let max = self.max_offset();
        self.offset = offset.clamp(0.0, max);
        self.at_end = max > 0.0 && offset >= max;
        self.anchor = self.anchor_at(self.offset);
        self.settle();
        (self.offset - before).abs() > 0.001
    }

    /// Scrolls no further than needed to show the whole row (its top, when it is taller than the view).
    pub fn scroll_into_view(&mut self, key: K) {
        let Some(i) = self.keys.iter().position(|&k| k == key) else {
            return;
        };
        // The first round may work with guesses; the second with the row's real height.
        for _ in 0..2 {
            let (top, height) = (self.top_of(i), self.height(key));
            let view = self.bounds.height();
            if top < self.offset {
                self.scroll_to(top);
            } else if top + height > self.offset + view {
                self.scroll_to(top.min(top + height - view));
            }
            self.measure_row(key);
        }
        self.settle();
    }

    /// The built rows in list order.
    fn built_rows(&self) -> impl Iterator<Item = (K, &Box<dyn Widget>)> {
        self.keys
            .iter()
            .filter_map(|&k| self.rows.get(&k).map(|row| (k, row)))
    }

    fn row_at(&self, x: f32, y: f32) -> Option<K> {
        if !self.bounds.contains(x, y) {
            return None;
        }
        self.built_rows()
            .find(|(_, row)| row.bounds().contains(x, y))
            .map(|(k, _)| k)
    }
}

impl<K: Copy + Eq + Hash + 'static, S: RowSource<K> + 'static> Widget for VirtualList<K, S> {
    fn id(&self) -> WidgetId {
        self.id
    }

    /// The height of everything, up to the room there is.
    fn measure(&mut self, constraints: Constraints) -> Size {
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            0.0
        };
        let room = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            UNLIMITED
        };
        let before = self.row_width();
        let held = self.bounds;
        self.bounds = Rect::from_xywh(held.left, held.top, width, room);
        if (self.row_width() - before).abs() > 0.01 {
            self.heights.clear();
        }
        self.take_keys();
        self.settle();
        let height = self.content().min(room);
        constraints.constrain(Size::new(width, height))
    }

    fn arrange(&mut self, bounds: Rect) {
        let width = self.row_width();
        self.bounds = bounds;
        if (self.row_width() - width).abs() > 0.01 {
            self.heights.clear();
        }
        self.take_keys();
        self.settle();
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let PaintCtx {
            canvas,
            theme,
            focused,
            hovered,
            window_focused,
            keyboard,
            disabled,
        } = ctx;
        canvas.with_clip_rect(self.bounds, |canvas| {
            let mut inner = PaintCtx {
                canvas,
                theme,
                focused: *focused,
                hovered: *hovered,
                window_focused: *window_focused,
                keyboard: *keyboard,
                disabled: *disabled,
            };
            for (_, row) in self.built_rows() {
                let b = row.bounds();
                if b.bottom > self.bounds.top && b.top < self.bounds.bottom {
                    row.paint(&mut inner);
                }
            }
        });
        self.bar.paint(ctx, self.span());
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        for (_, row) in self.built_rows() {
            row.access(out);
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        if !self.bounds.contains(x, y) {
            return None;
        }
        if self.span().track().is_some_and(|t| t.contains(x, y)) {
            return Some(self.id);
        }
        self.row_at(x, y)
            .and_then(|k| self.rows.get(&k)?.hit_test(x, y))
            .or(Some(self.id))
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        self.row_at(x, y)
            .and_then(|k| self.rows.get(&k))
            .map_or(CursorKind::Arrow, |row| row.cursor(x, y))
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.row_at(x, y)
            .and_then(|k| self.rows.get(&k))
            .and_then(|row| row.tooltip(x, y))
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        for (_, row) in self.built_rows() {
            row.collect_focusable(out);
        }
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        if let Event::MouseWheel { delta, x, y } = *event {
            if let Some(key) = self.row_at(x, y)
                && let Some(row) = self.rows.get_mut(&key)
            {
                let response = row.on_event(event, ctx);
                if response.handled {
                    return response;
                }
            }
            let to = self.offset - delta as f32 / 120.0 * NOTCH;
            return if self.scroll_to(to) {
                EventResponse::REPAINT
            } else {
                EventResponse::IGNORED
            };
        }
        let mut repaint = false;
        match self.bar.event(event, self.span()) {
            BarHit::Take => return EventResponse::REPAINT.with_capture(self.id),
            BarHit::Release => return EventResponse::REPAINT.with_release_capture(),
            BarHit::To(y) => {
                self.scroll_to(y);
                return EventResponse::REPAINT;
            }
            BarHit::Repaint if self.bar.dragging() || self.bar.hovered() => {
                return EventResponse::IGNORED.with_repaint();
            }
            BarHit::Repaint => repaint = true,
            BarHit::Pass => {}
        }
        let at = match *event {
            Event::MouseMove { x, y }
            | Event::MouseDown { x, y, .. }
            | Event::MouseDoubleClick { x, y, .. }
            | Event::MouseUp { x, y, .. } => self.row_at(x, y),
            _ => None,
        };
        let mut response = at
            .and_then(|k| self.rows.get_mut(&k))
            .map_or(EventResponse::IGNORED, |row| row.on_event(event, ctx));
        response.needs_repaint |= repaint;
        response
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        if self.id == target {
            return Some(self.on_event(event, ctx));
        }
        let found = self
            .rows
            .iter_mut()
            .find_map(|(&k, row)| Some((k, row.dispatch_to(target, event, ctx)?)));
        let (key, response) = found?;
        match event {
            Event::FocusGained => {
                self.focused_row = Some(key);
                if ctx.keyboard {
                    self.scroll_into_view(key);
                }
            }
            Event::FocusLost if self.focused_row == Some(key) => self.focused_row = None,
            _ => {}
        }
        Some(response)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests;
