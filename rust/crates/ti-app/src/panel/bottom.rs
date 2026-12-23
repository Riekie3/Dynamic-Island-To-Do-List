//! What sits under the list (the reminder, undo and message bars, the progress line, the counts and the filter), and
//! the search box that takes the place of the switcher and the add box. Markup: `PanelView.xaml`.

use std::time::{Duration, Instant};

use ti_bridge::{Bars, Command, Footer};
use ti_ui::anim::{Animator, Ease};
use ti_ui::controls::{BoxStyle, Button, ButtonStyle, TextBox};
use ti_ui::graphics::{Canvas, Rect, Transform2D};
use ti_ui::text::{TextStyle, installed_font};
use ti_ui::theme::ICON_FONTS;
use ti_ui::widget::{
    Composite, Constraints, Event, EventCtx, EventResponse, PaintCtx, Size, Widget, WidgetId,
};

use super::acts::{Act, Actions, Part};
use super::widgets::Said;

const REMINDER: u32 = 1;
const UNDO: u32 = 2;
const NOTICE: u32 = 3;
const PROGRESS: u32 = 4;
const SLIDE: u32 = 5;
const BAR: f32 = 40.0;
const GAP: f32 = 6.0;
const SEGMENT: f32 = 76.0;
const FILTERS: [&str; 3] = ["Active", "Completed", "All"];
const VK_ESCAPE: u16 = 0x1B;

fn button(actions: &mut Actions, style: ButtonStyle, act: Act) -> Button {
    Button::new(style, actions.add(Part::Bars, act))
}

fn send(command: &Command<'_>) -> Act {
    Act::send(command)
}

/// `FontSize="12"` link with its own side padding.
fn link(actions: &mut Actions, command: &Command<'_>, text: &str, name: &str) -> Button {
    button(actions, ButtonStyle::Link, send(command))
        .label(text)
        .name(name)
        .font_size(12.0)
}

fn cross(actions: &mut Actions, command: &Command<'_>, name: &str) -> Button {
    button(actions, ButtonStyle::Icon, send(command))
        .icon('\u{E711}')
        .font_size(11.0)
        .size(Some(28.0), Some(28.0))
        .name(name)
        .tooltip_text("Dismiss")
}

pub struct Bottom {
    id: WidgetId,
    bounds: Rect,
    bars: Bars,
    footer: Footer,
    searching: bool,
    done: Button,
    snooze: [Button; 3],
    dismiss_reminder: Button,
    undo: Button,
    notice_action: Button,
    dismiss_notice: Button,
    filters: [Button; 3],
    filter: usize,
    /// Nothing moves the first time.
    shown: bool,
    anim: Animator,
    /// The words of the three bars and of the counts.
    said: [Said; 4],
    rects: [Rect; 3],
}

impl Bottom {
    pub fn new(actions: &mut Actions) -> Self {
        let choice = |choice| Command::ReminderSnooze { choice };
        let snooze = [
            ("TenMinutes", "10 min", "Reminder snooze 10 minutes"),
            ("OneHour", "1 hour", "Reminder snooze 1 hour"),
            ("Tomorrow", "Tomorrow", "Reminder snooze until tomorrow"),
        ]
        .map(|(which, text, name)| link(actions, &choice(which), text, name));
        let filters = FILTERS.map(|filter| {
            button(
                actions,
                ButtonStyle::Segment,
                send(&Command::SetFilter { filter }),
            )
            .label(filter)
            .size(Some(SEGMENT), Some(28.0))
            .group(7)
        });
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
            bars: Bars::default(),
            footer: Footer::default(),
            searching: false,
            done: link(actions, &Command::ReminderDone, "Done", "Reminder Done"),
            snooze,
            dismiss_reminder: cross(actions, &Command::DismissReminder, "Dismiss reminder"),
            undo: button(actions, ButtonStyle::Link, send(&Command::Undo))
                .label("Undo")
                .name("Undo"),
            notice_action: button(actions, ButtonStyle::Link, send(&Command::NoticeAction)),
            dismiss_notice: cross(actions, &Command::DismissNotice, "Dismiss message"),
            filters,
            filter: 0,
            shown: false,
            anim: Animator::new(),
            said: [Said::new(), Said::new(), Said::new(), Said::new()],
            rects: [Rect::default(); 3],
        }
    }

    pub fn update(
        &mut self,
        bars: &Bars,
        footer: &Footer,
        filter: &str,
        searching: bool,
        normal: Duration,
        now: Instant,
    ) {
        let normal = if self.shown { normal } else { Duration::ZERO };
        let was = [
            self.bars.reminder.is_some(),
            self.bars.undo.is_some(),
            self.bars.notice.is_some(),
        ];
        let is = [
            bars.reminder.is_some(),
            bars.undo.is_some(),
            bars.notice.is_some(),
        ];
        for (key, (was, is)) in [REMINDER, UNDO, NOTICE]
            .into_iter()
            .zip(was.into_iter().zip(is))
        {
            if is && !was {
                if normal.is_zero() {
                    self.anim.stop(key, 1.0);
                } else {
                    self.anim.stop(key, 0.0);
                    self.anim.to(key, 1.0, normal, Ease::Decelerate, now);
                }
            }
        }
        if let Some(action) = bars.notice.as_ref().and_then(|n| n.action.clone()) {
            let id = self.notice_action.id();
            self.notice_action = self.named_action(id, &action);
        }
        let index = FILTERS.iter().position(|&f| f == filter).unwrap_or(0);
        // The line and the marker only move when their value did.
        for (key, value, changed) in [
            (
                PROGRESS,
                footer.fraction,
                footer.fraction != self.footer.fraction,
            ),
            (SLIDE, index as f64, index != self.filter),
        ] {
            if normal.is_zero() {
                self.anim.stop(key, value);
            } else if changed {
                self.anim.to(key, value, normal, Ease::Decelerate, now);
            }
        }
        for (i, button) in self.filters.iter_mut().enumerate() {
            button.set_selected(i == index);
        }
        self.filter = index;
        let words = [
            bars.reminder.as_ref().map(|b| b.text.as_str()),
            bars.undo.as_ref().map(|b| b.text.as_str()),
            bars.notice.as_ref().map(|b| b.text.as_str()),
            Some(footer.text.as_str()),
        ];
        for (said, words) in self.said.iter_mut().zip(words) {
            said.set(words.unwrap_or_default());
        }
        self.bars = bars.clone();
        self.footer = footer.clone();
        self.searching = searching;
        self.shown = true;
    }

    /// The button of the message with its new words, keeping its action and its place in the focus order.
    fn named_action(&self, id: WidgetId, text: &str) -> Button {
        Button::new(ButtonStyle::Link, self.notice_action.action())
            .label(text)
            .name(text)
            .with_id(id)
    }

    pub fn needs_frames(&self) -> bool {
        self.anim.is_active()
    }

    pub fn tick(&mut self, now: Instant) {
        self.anim.tick(now);
    }

    fn height(&self) -> f32 {
        let bars = [
            self.bars.reminder.is_some(),
            self.bars.undo.is_some(),
            self.bars.notice.is_some(),
        ]
        .into_iter()
        .filter(|&b| b)
        .count() as f32;
        let row = if self.searching { 16.0 } else { 32.0 };
        4.0 + bars * (BAR + GAP) + 10.0 + 8.0 + row
    }

    fn line_top(&self) -> f32 {
        let row = if self.searching { 16.0 } else { 32.0 };
        self.bounds.bottom - row - 8.0 - 2.0
    }

    /// The filter's grey box.
    fn segments(&self) -> Rect {
        Rect::from_xywh(
            self.bounds.right - SEGMENT * 3.0 - 4.0,
            self.bounds.bottom - 32.0,
            SEGMENT * 3.0 + 4.0,
            32.0,
        )
    }

    /// Draws one bar where it is in its way up.
    fn bar(
        &self,
        ctx: &mut PaintCtx<'_, '_>,
        key: u32,
        rect: Rect,
        draw: impl FnOnce(&mut PaintCtx<'_, '_>),
    ) {
        let v = self.anim.value_or(key, 1.0) as f32;
        if v <= 0.0 {
            return;
        }
        let around = Rect::new(
            rect.left - 2.0,
            rect.top - 2.0,
            rect.right + 2.0,
            rect.bottom + 10.0,
        );
        let PaintCtx {
            canvas,
            theme,
            focused,
            hovered,
            window_focused,
            keyboard,
            disabled,
        } = ctx;
        let inside = |canvas: &mut Canvas<'_>| {
            canvas.fill_rounded_rect(rect, 12.0, theme.surface_raised);
            draw(&mut PaintCtx {
                canvas,
                theme,
                focused: *focused,
                hovered: *hovered,
                window_focused: *window_focused,
                keyboard: *keyboard,
                disabled: *disabled,
            });
        };
        let place = Transform2D::translate(0.0, (1.0 - v) * 8.0);
        canvas.with_opacity_layer(v, around, |c| c.with_transform(place, inside));
    }
}

fn words(color: ti_ui::graphics::Color, size: f32) -> TextStyle {
    TextStyle::body(size, color).with_vertical_center(true)
}

impl Composite for Bottom {
    fn parts(&self) -> Vec<&dyn Widget> {
        let mut parts: Vec<&dyn Widget> = self.said.iter().map(|s| s as &dyn Widget).collect();
        if let Some(reminder) = &self.bars.reminder {
            if reminder.can_done {
                parts.push(&self.done);
            }
            if reminder.can_snooze {
                parts.extend(self.snooze.iter().map(|b| b as &dyn Widget));
            }
            parts.push(&self.dismiss_reminder);
        }
        if self.bars.undo.is_some() {
            parts.push(&self.undo);
        }
        if let Some(notice) = &self.bars.notice {
            if notice.action.is_some() {
                parts.push(&self.notice_action);
            }
            parts.push(&self.dismiss_notice);
        }
        if !self.searching {
            parts.extend(self.filters.iter().map(|b| b as &dyn Widget));
        }
        parts
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        let mut parts: Vec<&mut dyn Widget> =
            self.said.iter_mut().map(|s| s as &mut dyn Widget).collect();
        if let Some(reminder) = &self.bars.reminder {
            if reminder.can_done {
                parts.push(&mut self.done);
            }
            if reminder.can_snooze {
                parts.extend(self.snooze.iter_mut().map(|b| b as &mut dyn Widget));
            }
            parts.push(&mut self.dismiss_reminder);
        }
        if self.bars.undo.is_some() {
            parts.push(&mut self.undo);
        }
        if let Some(notice) = &self.bars.notice {
            if notice.action.is_some() {
                parts.push(&mut self.notice_action);
            }
            parts.push(&mut self.dismiss_notice);
        }
        if !self.searching {
            parts.extend(self.filters.iter_mut().map(|b| b as &mut dyn Widget));
        }
        parts
    }
}

impl Widget for Bottom {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        Size::new(constraints.max_width, self.height())
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let loose = Constraints::UNBOUNDED;
        let mut y = bounds.top + 4.0;
        self.rects = [Rect::default(); 3];
        let place = |button: &mut Button, right: f32, top: f32| {
            let size = button.measure(loose);
            button.arrange(Rect::from_xywh(
                right - size.width,
                top + (BAR - size.height) / 2.0,
                size.width,
                size.height,
            ));
            right - size.width
        };
        let mut next = |on: bool| {
            on.then(|| {
                let rect = Rect::from_xywh(bounds.left, y + GAP, bounds.width(), BAR);
                y += GAP + BAR;
                rect
            })
        };
        if let Some(rect) = next(self.bars.reminder.is_some()) {
            self.rects[0] = rect;
            let mut right = place(&mut self.dismiss_reminder, rect.right - 6.0, rect.top);
            let (can_done, can_snooze) = self
                .bars
                .reminder
                .as_ref()
                .map_or((false, false), |r| (r.can_done, r.can_snooze));
            if can_snooze {
                for button in self.snooze.iter_mut().rev() {
                    right = place(button, right, rect.top);
                }
            }
            if can_done {
                place(&mut self.done, right, rect.top);
            }
        }
        if let Some(rect) = next(self.bars.undo.is_some()) {
            self.rects[1] = rect;
            place(&mut self.undo, rect.right - 6.0, rect.top);
        }
        if let Some(rect) = next(self.bars.notice.is_some()) {
            self.rects[2] = rect;
            let right = place(&mut self.dismiss_notice, rect.right - 6.0, rect.top);
            place(&mut self.notice_action, right, rect.top);
        }
        for (said, rect) in self.said.iter_mut().zip(self.rects) {
            said.arrange(rect);
        }
        let row = if self.searching { 16.0 } else { 32.0 };
        self.said[3].arrange(Rect::from_xywh(
            bounds.left,
            bounds.bottom - row,
            (bounds.width() - SEGMENT * 3.0 - 4.0).max(0.0),
            row,
        ));
        let inner = self.segments();
        for (i, button) in self.filters.iter_mut().enumerate() {
            let x = inner.left + 2.0 + SEGMENT * i as f32;
            button.arrange(Rect::from_xywh(x, inner.top + 2.0, SEGMENT, 28.0));
        }
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let theme = ctx.theme;
        if let Some(reminder) = &self.bars.reminder {
            let rect = self.rects[0];
            let mut parts: Vec<&dyn Widget> = Vec::new();
            if reminder.can_done {
                parts.push(&self.done);
            }
            if reminder.can_snooze {
                parts.extend(self.snooze.iter().map(|b| b as &dyn Widget));
            }
            let left = parts
                .first()
                .map_or(self.dismiss_reminder.bounds().left, |p| p.bounds().left);
            let at = Rect::new(rect.left + 14.0, rect.top, left - 6.0, rect.bottom);
            self.bar(ctx, REMINDER, rect, |ctx| {
                ctx.canvas
                    .draw_text(&reminder.text, at, &words(ctx.theme.text_primary, 13.0));
                for part in parts {
                    part.paint(ctx);
                }
                self.dismiss_reminder.paint(ctx);
            });
        }
        if let Some(undo) = &self.bars.undo {
            let rect = self.rects[1];
            let at = Rect::new(
                rect.left + 14.0,
                rect.top,
                self.undo.bounds().left,
                rect.bottom,
            );
            self.bar(ctx, UNDO, rect, |ctx| {
                ctx.canvas
                    .draw_text(&undo.text, at, &words(ctx.theme.text_primary, 13.0));
                self.undo.paint(ctx);
            });
        }
        if let Some(notice) = &self.bars.notice {
            let rect = self.rects[2];
            let end = if notice.action.is_some() {
                self.notice_action.bounds().left
            } else {
                self.dismiss_notice.bounds().left
            };
            let at = Rect::new(rect.left + 14.0, rect.top, end, rect.bottom);
            self.bar(ctx, NOTICE, rect, |ctx| {
                let color = if notice.error {
                    ctx.theme.overdue
                } else {
                    ctx.theme.text_primary
                };
                ctx.canvas.draw_text(&notice.text, at, &words(color, 13.0));
                if notice.action.is_some() {
                    self.notice_action.paint(ctx);
                }
                self.dismiss_notice.paint(ctx);
            });
        }
        if !self.searching {
            let line = Rect::from_xywh(self.bounds.left, self.line_top(), self.bounds.width(), 2.0);
            ctx.canvas
                .fill_rounded_rect(line, 1.0, theme.surface_raised);
            let fraction = self.anim.value_or(PROGRESS, self.footer.fraction) as f32;
            if fraction > 0.0 {
                let done =
                    Rect::from_xywh(line.left, line.top, line.width() * fraction.min(1.0), 2.0);
                ctx.canvas.fill_rounded_rect(done, 1.0, theme.accent);
            }
        }
        let row = if self.searching { 16.0 } else { 32.0 };
        let at = Rect::new(
            self.bounds.left,
            self.bounds.bottom - row,
            self.segments().left,
            self.bounds.bottom,
        );
        let style = words(theme.text_secondary, 12.0);
        ctx.canvas.draw_text(&self.footer.text, at, &style);
        if !self.searching {
            let inner = self.segments();
            ctx.canvas
                .fill_rounded_rect(inner, 10.0, theme.surface_raised);
            let slide = self.anim.value_or(SLIDE, self.filter as f64) as f32;
            let marker = Rect::from_xywh(
                inner.left + 2.0 + SEGMENT * slide,
                inner.top + 2.0,
                SEGMENT,
                28.0,
            );
            ctx.canvas
                .fill_rounded_rect(marker, 8.0, theme.surface_pressed);
            for button in &self.filters {
                button.paint(ctx);
            }
        }
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        self.event_parts(event, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.dispatch_parts(target, event, ctx)
    }
}

/// The search box with its cross.
pub struct SearchBar {
    id: WidgetId,
    bounds: Rect,
    pub text: TextBox,
    close: Button,
}

impl SearchBar {
    pub const HEIGHT: f32 = 50.0;

    pub fn new(actions: &mut Actions) -> Self {
        let text = TextBox::new(BoxStyle::QuickAdd, "Search all lists", "")
            .hint("Search all lists")
            .max_units(200)
            .on_change(actions.add(Part::Header, Act::SearchTyped))
            .on_preview_key(
                VK_ESCAPE,
                false,
                actions.add(Part::Header, send(&Command::EndSearch)),
            )
            .on_menu(actions.add(Part::Header, Act::EditMenu));
        let close = Button::new(
            ButtonStyle::Icon,
            actions.add(Part::Header, send(&Command::EndSearch)),
        )
        .icon('\u{E711}')
        .font_size(11.0)
        .name("Close search")
        .tooltip_text("Close search (Esc)");
        Self {
            id: WidgetId::next(),
            bounds: Rect::default(),
            text,
            close,
        }
    }
}

impl Composite for SearchBar {
    fn parts(&self) -> Vec<&dyn Widget> {
        vec![&self.text, &self.close]
    }

    fn parts_mut(&mut self) -> Vec<&mut dyn Widget> {
        vec![&mut self.text, &mut self.close]
    }
}

impl Widget for SearchBar {
    ti_ui::composite_widget!();

    fn measure(&mut self, constraints: Constraints) -> Size {
        Size::new(constraints.max_width, Self::HEIGHT)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.close.arrange(Rect::from_xywh(
            bounds.right - 39.0,
            bounds.top + 9.0,
            32.0,
            32.0,
        ));
        let left = bounds.left + 14.0 + 13.0 + 10.0;
        let width = (bounds.right - 39.0 - 8.0 - left).max(0.0);
        let height = self
            .text
            .measure(Constraints {
                max_width: width,
                ..Constraints::UNBOUNDED
            })
            .height;
        let top = bounds.top + (Self::HEIGHT - height) / 2.0;
        self.text.arrange(Rect::from_xywh(left, top, width, height));
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        ctx.canvas
            .fill_rounded_rect(self.bounds, 14.0, ctx.theme.surface_raised);
        let glass = TextStyle::body(13.0, ctx.theme.text_tertiary)
            .with_family(installed_font(&ICON_FONTS))
            .with_vertical_center(true)
            .with_ellipsis(false);
        let at = Rect::from_xywh(self.bounds.left + 14.0, self.bounds.top, 16.0, Self::HEIGHT);
        ctx.canvas.draw_text("\u{E721}", at, &glass);
        self.paint_parts(ctx);
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        self.event_parts(event, ctx)
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.dispatch_parts(target, event, ctx)
    }
}
