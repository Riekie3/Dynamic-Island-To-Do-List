//! `MiniCalendar`: a month of six weeks, starting on the first weekday of the Windows language.

use std::any::Any;

use ti_win::locale::CalendarNames;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};

use crate::access::{AccessNode, Role};
use crate::controls::{ButtonStyle, DayKind, State, icon_font, look};
use crate::graphics::Rect;
use crate::text::{TextAlign, TextStyle};
use crate::widget::{
    ActionId, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};
use crate::window::{CursorKind, MouseButton};

const WIDTH: f32 = 250.0;
const HEADER: f32 = 28.0;
/// Below the header, then the weekday letters with their 2 px margin.
const WEEKDAY_TOP: f32 = HEADER + 6.0;
const DAYS_TOP: f32 = WEEKDAY_TOP + 17.0;
const DAY_HEIGHT: f32 = 30.0;

/// A day of the calendar people use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    /// Days since 1970-01-01.
    fn days(self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let of_era = year - era * 400;
        let month = i64::from((self.month + 9) % 12);
        let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
        era * 146_097 + day_of_era - 719_468
    }

    fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400) as i32 + i32::from(month <= 2);
        Self { year, month, day }
    }

    pub fn add_days(self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }

    /// 0 is Sunday.
    pub fn weekday(self) -> u32 {
        (self.days() + 4).rem_euclid(7) as u32
    }
}

/// The 42 days shown for a month.
pub fn month_grid(year: i32, month: u32, first_weekday: u32) -> [Date; 42] {
    let first = Date::new(year, month, 1);
    let lead = (first.weekday() + 7 - first_weekday % 7) % 7;
    let start = first.add_days(-i64::from(lead));
    std::array::from_fn(|i| start.add_days(i as i64))
}

/// What the pointer or the keyboard is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Previous,
    Next,
    Day(usize),
}

pub struct Calendar {
    id: WidgetId,
    names: CalendarNames,
    today: Date,
    selected: Option<Date>,
    year: i32,
    month: u32,
    action: ActionId,
    /// The day the arrow keys are on.
    cursor: Option<Date>,
    hover: Option<Spot>,
    chosen: Option<Date>,
    /// Two header buttons and the days, for screen readers.
    nodes: Vec<WidgetId>,
    bounds: Rect,
}

impl Calendar {
    /// `action` is reported when a day is picked; [`Calendar::chosen`] says which.
    pub fn new(
        names: CalendarNames,
        today: Date,
        selected: Option<Date>,
        action: ActionId,
    ) -> Self {
        let shown = selected.unwrap_or(today);
        Self {
            id: WidgetId::next(),
            names,
            today,
            selected,
            year: shown.year,
            month: shown.month,
            action,
            cursor: None,
            hover: None,
            chosen: None,
            nodes: (0..44).map(|_| WidgetId::next()).collect(),
            bounds: Rect::default(),
        }
    }

    pub fn chosen(&self) -> Option<Date> {
        self.chosen
    }

    pub fn shown(&self) -> (i32, u32) {
        (self.year, self.month)
    }

    pub fn title(&self) -> String {
        format!(
            "{} {}",
            self.names.months[self.month as usize - 1],
            self.year
        )
    }

    /// The weekday letters in the order of the columns.
    pub fn weekdays(&self) -> [&str; 7] {
        std::array::from_fn(|i| {
            self.names.days[(self.names.first_weekday as usize + i) % 7].as_str()
        })
    }

    pub fn days(&self) -> [Date; 42] {
        month_grid(self.year, self.month, self.names.first_weekday)
    }

    pub fn kind(&self, date: Date) -> DayKind {
        if self.selected == Some(date) {
            DayKind::Selected
        } else if date == self.today {
            DayKind::Today
        } else if date.month != self.month {
            DayKind::Other
        } else {
            DayKind::Normal
        }
    }

    pub fn change_month(&mut self, by: i32) {
        let months = self.year * 12 + self.month as i32 - 1 + by;
        self.year = months.div_euclid(12);
        self.month = months.rem_euclid(12) as u32 + 1;
        self.cursor = None;
    }

    fn previous_button(&self) -> Rect {
        Rect::from_xywh(self.bounds.left, self.bounds.top, HEADER, HEADER)
    }

    fn next_button(&self) -> Rect {
        Rect::from_xywh(self.bounds.right - HEADER, self.bounds.top, HEADER, HEADER)
    }

    /// The 34 x 30 button centred in a column.
    pub fn day_rect(&self, index: usize) -> Rect {
        let column = self.bounds.width() / 7.0;
        let x = self.bounds.left + column * (index % 7) as f32 + (column - 34.0) / 2.0;
        let y = self.bounds.top + DAYS_TOP + DAY_HEIGHT * (index / 7) as f32;
        Rect::from_xywh(x, y, 34.0, DAY_HEIGHT)
    }

    fn spot(&self, x: f32, y: f32) -> Option<Spot> {
        if self.previous_button().contains(x, y) {
            Some(Spot::Previous)
        } else if self.next_button().contains(x, y) {
            Some(Spot::Next)
        } else {
            (0..42)
                .find(|&i| self.day_rect(i).contains(x, y))
                .map(Spot::Day)
        }
    }

    fn pick(&mut self, date: Date) -> EventResponse {
        self.chosen = Some(date);
        self.selected = Some(date);
        let mut response = EventResponse::REPAINT;
        response.clicked = Some(self.action);
        response
    }

    fn arrow(&mut self, by: i64) {
        let from = match self.cursor {
            Some(date) => date.add_days(by),
            // The first arrow lands on the marked day of the month shown.
            None => [self.selected, Some(self.today)]
                .into_iter()
                .flatten()
                .find(|d| (d.year, d.month) == (self.year, self.month))
                .unwrap_or(Date::new(self.year, self.month, 1)),
        };
        (self.year, self.month) = (from.year, from.month);
        self.cursor = Some(from);
    }
}

impl Widget for Calendar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(WIDTH, DAYS_TOP + DAY_HEIGHT * 6.0))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        if self.spot(x, y).is_some() {
            CursorKind::Hand
        } else {
            CursorKind::Arrow
        }
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        let buttons = [
            ("Previous month", self.previous_button()),
            ("Next month", self.next_button()),
        ];
        for ((name, at), &id) in buttons.into_iter().zip(&self.nodes) {
            out.push(AccessNode::new(id, Role::Button, name, at));
        }
        for (i, date) in self.days().into_iter().enumerate() {
            let month = &self.names.months[date.month as usize - 1];
            let name = format!("{} {month} {}", date.day, date.year);
            let mut node = AccessNode::new(self.nodes[i + 2], Role::Button, name, self.day_rect(i));
            node.focused = self.cursor == Some(date);
            out.push(node);
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let theme = ctx.theme;
        let b = self.bounds;
        let centred = |size: f32, color| {
            TextStyle::body(size, color)
                .with_align(TextAlign::Center)
                .with_vertical_center(true)
                .with_ellipsis(false)
        };
        for (spot, at, glyph) in [
            (Spot::Previous, self.previous_button(), "\u{E76B}"),
            (Spot::Next, self.next_button(), "\u{E76C}"),
        ] {
            let state = State {
                hover: self.hover == Some(spot),
                ..State::default()
            };
            let l = look(
                ButtonStyle::Icon,
                state,
                theme,
                theme.surface,
                theme.surface,
            );
            if l.fill.a > 0.0 {
                ctx.canvas.fill_rounded_rect(at, 8.0, l.fill);
            }
            ctx.canvas
                .draw_text(glyph, at, &centred(14.0, l.text).with_family(icon_font()));
        }
        let title = Rect::new(b.left + HEADER, b.top, b.right - HEADER, b.top + HEADER);
        let style = centred(13.0, theme.text_primary).with_semi_bold(true);
        ctx.canvas.draw_text(&self.title(), title, &style);
        let column = b.width() / 7.0;
        for (i, name) in self.weekdays().into_iter().enumerate() {
            let at = Rect::from_xywh(
                b.left + column * i as f32,
                b.top + WEEKDAY_TOP,
                column,
                15.0,
            );
            ctx.canvas
                .draw_text(name, at, &centred(11.0, theme.text_tertiary));
        }
        for (i, date) in self.days().into_iter().enumerate() {
            let at = self.day_rect(i);
            let state = State {
                hover: self.hover == Some(Spot::Day(i)) || self.cursor == Some(date),
                day: self.kind(date),
                ..State::default()
            };
            let l = look(ButtonStyle::Day, state, theme, theme.surface, theme.surface);
            let cell = Rect::new(at.left + 1.0, at.top + 1.0, at.right - 1.0, at.bottom - 1.0);
            if l.fill.a > 0.0 {
                ctx.canvas.fill_rounded_rect(cell, 8.0, l.fill);
            }
            if l.border.a > 0.0 {
                ctx.canvas.draw_rounded_rect(cell, 7.5, l.border, 1.0);
            }
            ctx.canvas
                .draw_text(&date.day.to_string(), at, &centred(12.0, l.text));
        }
    }

    fn on_event(&mut self, event: &Event, _ctx: &mut EventCtx<'_>) -> EventResponse {
        match *event {
            Event::MouseMove { x, y } => {
                let spot = self.spot(x, y);
                if spot == std::mem::replace(&mut self.hover, spot) {
                    EventResponse::IGNORED
                } else {
                    EventResponse::REPAINT
                }
            }
            Event::MouseLeave => {
                self.hover = None;
                EventResponse::IGNORED.with_repaint()
            }
            Event::MouseUp {
                button: MouseButton::Left,
                x,
                y,
                ..
            } => match self.spot(x, y) {
                Some(Spot::Previous) => {
                    self.change_month(-1);
                    EventResponse::REPAINT
                }
                Some(Spot::Next) => {
                    self.change_month(1);
                    EventResponse::REPAINT
                }
                Some(Spot::Day(i)) => self.pick(self.days()[i]),
                None => EventResponse::HANDLED,
            },
            Event::MouseDown { .. } => EventResponse::HANDLED,
            Event::KeyDown { vk, .. } => {
                let is = |key: u16| vk == u32::from(key);
                let by = if is(VK_LEFT.0) {
                    -1
                } else if is(VK_RIGHT.0) {
                    1
                } else if is(VK_UP.0) {
                    -7
                } else if is(VK_DOWN.0) {
                    7
                } else if let Some(date) = self.cursor
                    && (is(VK_RETURN.0) || is(VK_SPACE.0))
                {
                    return self.pick(date);
                } else {
                    return EventResponse::IGNORED;
                };
                self.arrow(by);
                EventResponse::REPAINT
            }
            _ => EventResponse::IGNORED,
        }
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
