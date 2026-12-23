//! Themed message box: kind badge, scrollable message, custom button labels, and Escape always giving the
//! safest answer on screen.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::Foundation::HWND;

use crate::controls::{Button, Label};
use crate::dialogs::card_window::{CardWindow, CardWindowOptions};
use crate::geometry::icons;
use crate::graphics::{Color, Rect};
use crate::theme::ThemeColors;
use crate::widget::{
    Align, Constraints, Edges, PaintCtx, ScrollView, Size, Spacer, Stack, StackChild, Widget,
    WidgetId,
};

const CARD_WIDTH: f32 = 460.0;
const CARD_MAX_HEIGHT: f32 = 540.0;
const BODY_MAX_HEIGHT: f32 = 260.0;
const BADGE_SIZE: f32 = 44.0;
const BADGE_ICON_SIZE: f32 = 22.0;
const BADGE_STROKE_WIDTH: f32 = 1.8;
const BUTTON_MIN_WIDTH: f32 = 88.0;

/// Icon and accent tint displayed in the circular header badge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
    Question,
}

impl MessageKind {
    fn icon_and_color(self, theme: &ThemeColors) -> (&'static str, Color) {
        match self {
            Self::Success => (icons::CHECK, theme.chrome_ok),
            Self::Warning => (icons::WARNING, theme.chrome_warn),
            Self::Error => (icons::ERROR, theme.chrome_danger),
            Self::Question => (icons::QUESTION, theme.chrome_link),
            Self::Info => (icons::ABOUT, theme.chrome_link),
        }
    }
}

/// Button layout for [`MessageBox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageButtons {
    #[default]
    Ok,
    YesNo,
    YesNoCancel,
}

/// Answer returned by [`MessageBox::show`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageResult {
    #[default]
    None,
    Ok,
    Yes,
    No,
    Cancel,
}

/// Parameters for displaying or rendering a [`MessageBox`].
#[derive(Clone, Debug)]
pub struct MessageBoxOptions<'a> {
    pub title: &'a str,
    pub message: &'a str,
    pub buttons: MessageButtons,
    pub kind: MessageKind,
    pub yes_label: Option<&'a str>,
    pub no_label: Option<&'a str>,
    pub danger_yes: bool,
}

impl<'a> MessageBoxOptions<'a> {
    pub fn new(title: &'a str, message: &'a str) -> Self {
        Self {
            title,
            message,
            buttons: MessageButtons::Ok,
            kind: MessageKind::Info,
            yes_label: None,
            no_label: None,
            danger_yes: false,
        }
    }

    pub fn with_buttons(mut self, buttons: MessageButtons) -> Self {
        self.buttons = buttons;
        self
    }

    pub fn with_kind(mut self, kind: MessageKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn with_labels(mut self, yes_label: &'a str, no_label: &'a str) -> Self {
        self.yes_label = Some(yes_label);
        self.no_label = Some(no_label);
        self
    }

    pub fn with_yes_label(mut self, yes_label: &'a str) -> Self {
        self.yes_label = Some(yes_label);
        self
    }

    pub fn with_danger_yes(mut self, danger_yes: bool) -> Self {
        self.danger_yes = danger_yes;
        self
    }

    /// Returns the safest answer on screen — used when the user presses Escape
    /// or closes the window directly .
    pub fn safest_result(&self) -> MessageResult {
        safest_result(self.buttons)
    }
}

/// Maps each button layout to its safest answer (Escape / Alt+F4).
pub const fn safest_result(buttons: MessageButtons) -> MessageResult {
    match buttons {
        MessageButtons::Ok => MessageResult::Ok,
        MessageButtons::YesNo => MessageResult::No,
        MessageButtons::YesNoCancel => MessageResult::Cancel,
    }
}

/// Circular 44×44 header badge drawing the kind icon.
struct KindBadge {
    id: WidgetId,
    kind: MessageKind,
    bounds: Rect,
}

impl KindBadge {
    fn new(kind: MessageKind) -> Self {
        Self {
            id: WidgetId::next(),
            kind,
            bounds: Rect::default(),
        }
    }
}

impl Widget for KindBadge {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(BADGE_SIZE, BADGE_SIZE))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut PaintCtx<'_, '_>) {
        let radius = self.bounds.width().min(self.bounds.height()) * 0.5;
        ctx.canvas
            .fill_rounded_rect(self.bounds, radius, ctx.theme.chrome_row);
        let (path, ink) = self.kind.icon_and_color(ctx.theme);
        let ix = self.bounds.left + (self.bounds.width() - BADGE_ICON_SIZE) * 0.5;
        let iy = self.bounds.top + (self.bounds.height() - BADGE_ICON_SIZE) * 0.5;
        ctx.canvas.draw_line_icon(
            path,
            Rect::from_xywh(ix, iy, BADGE_ICON_SIZE, BADGE_ICON_SIZE),
            icons::GRID_SIZE,
            BADGE_STROKE_WIDTH,
            ink,
        );
    }

    fn hit_test(&self, _x: f32, _y: f32) -> Option<WidgetId> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

struct BuiltDialog {
    root: Box<dyn Widget>,
    card_height: f32,
    initial_focus: WidgetId,
    #[cfg(test)]
    yes_id: WidgetId,
    #[cfg(test)]
    no_id: Option<WidgetId>,
    #[cfg(test)]
    cancel_id: Option<WidgetId>,
    result: Rc<Cell<MessageResult>>,
    done: Rc<Cell<bool>>,
}

fn build_dialog(opts: &MessageBoxOptions<'_>) -> BuiltDialog {
    let result = Rc::new(Cell::new(MessageResult::None));
    let done = Rc::new(Cell::new(false));

    let finish = |answer: MessageResult,
                  result_cell: &Rc<Cell<MessageResult>>,
                  done_cell: &Rc<Cell<bool>>| {
        let res = Rc::clone(result_cell);
        let d = Rc::clone(done_cell);
        move || {
            res.set(answer);
            d.set(true);
        }
    };

    // Header row: circular kind badge + bold display title.
    let mut header = Stack::horizontal().with_cross_align(Align::Center);
    header.push_child(
        StackChild::fixed(Box::new(KindBadge::new(opts.kind)))
            .with_margin(Edges::new(0.0, 0.0, 16.0, 0.0)),
    );
    header.push_flex(
        Box::new(
            Label::card_title(opts.title)
                .with_font_size(20.0)
                .with_semi_bold(true)
                .with_wrap(true),
        ),
        1.0,
    );

    // Body: scrollable wrapped message (`MaxHeight = 260`).
    let body = ScrollView::new(Box::new(
        Label::body(opts.message)
            .with_font_size(14.0)
            .with_wrap(true),
    ))
    .with_max_height(BODY_MAX_HEIGHT);

    // Footer button row (right-aligned, 10 DIP spacing).
    let mut footer = Stack::horizontal()
        .with_spacing(10.0)
        .with_cross_align(Align::Center);
    footer.push_flex(Box::new(Spacer::new(0.0, 0.0)), 1.0);

    #[cfg_attr(not(test), allow(unused_variables))]
    let cancel_id = if opts.buttons == MessageButtons::YesNoCancel {
        let btn = Button::plain("Cancel")
            .with_min_width(BUTTON_MIN_WIDTH)
            .with_on_click(finish(MessageResult::Cancel, &result, &done));
        let id = btn.id();
        footer.push(Box::new(btn));
        Some(id)
    } else {
        None
    };

    let no_id = if opts.buttons != MessageButtons::Ok {
        let label = opts.no_label.unwrap_or("No");
        let btn = Button::plain(label)
            .with_min_width(BUTTON_MIN_WIDTH)
            .with_on_click(finish(MessageResult::No, &result, &done));
        let id = btn.id();
        footer.push(Box::new(btn));
        Some(id)
    } else {
        None
    };

    let yes_label = opts.yes_label.unwrap_or(match opts.buttons {
        MessageButtons::Ok => "OK",
        MessageButtons::YesNo | MessageButtons::YesNoCancel => "Yes",
    });
    let yes_answer = match opts.buttons {
        MessageButtons::Ok => MessageResult::Ok,
        MessageButtons::YesNo | MessageButtons::YesNoCancel => MessageResult::Yes,
    };
    let yes_btn = if opts.danger_yes {
        Button::danger(yes_label)
    } else {
        Button::accent(yes_label)
    }
    .with_min_width(BUTTON_MIN_WIDTH)
    .with_on_click(finish(yes_answer, &result, &done));
    let yes_id = yes_btn.id();
    footer.push(Box::new(yes_btn));

    let mut content = Stack::vertical().with_padding(Edges::new(28.0, 26.0, 28.0, 24.0));
    content.push(Box::new(header));
    content
        .push_child(StackChild::fixed(Box::new(body)).with_margin(Edges::new(0.0, 16.0, 0.0, 0.0)));
    content.push_child(
        StackChild::fixed(Box::new(footer)).with_margin(Edges::new(0.0, 26.0, 0.0, 0.0)),
    );

    let mut root: Box<dyn Widget> = Box::new(content);
    let measured = root.measure(Constraints {
        min_width: CARD_WIDTH,
        max_width: CARD_WIDTH,
        min_height: 0.0,
        max_height: CARD_MAX_HEIGHT,
    });
    let card_height = measured.height.ceil().max(156.0);

    // Matches `Loaded += (_, _) => (dangerYes ? BtnNo : BtnYes).Focus();`
    let initial_focus = if opts.danger_yes {
        no_id.unwrap_or(yes_id)
    } else {
        yes_id
    };

    BuiltDialog {
        root,
        card_height,
        initial_focus,
        #[cfg(test)]
        yes_id,
        #[cfg(test)]
        no_id,
        #[cfg(test)]
        cancel_id,
        result,
        done,
    }
}

/// Modal message box.
pub struct MessageBox;

impl MessageBox {
    /// Shows the message box modally and returns the user's answer (or the
    /// safest answer when dismissed via Escape or Alt+F4).
    pub fn show(
        owner: Option<HWND>,
        is_light: bool,
        opts: &MessageBoxOptions<'_>,
    ) -> MessageResult {
        let built = build_dialog(opts);
        let safe = opts.safest_result();

        let close_result = Rc::clone(&built.result);
        let close_done = Rc::clone(&built.done);

        let mut win_opts = CardWindowOptions::new(opts.title, CARD_WIDTH, built.card_height);
        win_opts.owner = owner;
        win_opts.on_close = Some(Box::new(move || {
            if close_result.get() == MessageResult::None {
                close_result.set(safe);
            }
            close_done.set(true);
        }));

        if !opts.danger_yes {
            let enter_result = Rc::clone(&built.result);
            let enter_done = Rc::clone(&built.done);
            let enter_answer = match opts.buttons {
                MessageButtons::Ok => MessageResult::Ok,
                MessageButtons::YesNo | MessageButtons::YesNoCancel => MessageResult::Yes,
            };
            win_opts.on_enter = Some(Box::new(move || {
                enter_result.set(enter_answer);
                enter_done.set(true);
            }));
        }

        let Ok(window) = CardWindow::new(win_opts, is_light, built.root) else {
            return safe;
        };
        window.focus_widget(built.initial_focus);
        window.run_modal(owner, &built.done);

        match built.result.get() {
            MessageResult::None => safe,
            chosen => chosen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::{Event, WidgetHost};
    use crate::window::{Modifiers, MouseButton};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_SPACE};

    fn click_widget(host: &mut WidgetHost, target: WidgetId) {
        let theme = ThemeColors::DARK;
        let mut rect = None;
        find_bounds(host.root(), target, &mut rect);
        let r = rect.expect("target widget must exist");
        let cx = (r.left + r.right) * 0.5;
        let cy = (r.top + r.bottom) * 0.5;
        host.handle_event(
            Event::MouseDown {
                button: MouseButton::Left,
                x: cx,
                y: cy,
                modifiers: Modifiers::default(),
            },
            None,
            &theme,
            false,
        );
        host.handle_event(
            Event::MouseUp {
                button: MouseButton::Left,
                x: cx,
                y: cy,
                modifiers: Modifiers::default(),
            },
            None,
            &theme,
            false,
        );
    }

    fn find_bounds(widget: &dyn Widget, target: WidgetId, out: &mut Option<Rect>) {
        if widget.id() == target {
            *out = Some(widget.bounds());
            return;
        }
        if let Some(stack) = widget.as_any().downcast_ref::<Stack>() {
            for c in stack.children() {
                find_bounds(c.widget.as_ref(), target, out);
            }
        }
    }

    #[test]
    fn safest_result_matches_csharp_escape_rules() {
        assert_eq!(safest_result(MessageButtons::Ok), MessageResult::Ok);
        assert_eq!(safest_result(MessageButtons::YesNo), MessageResult::No);
        assert_eq!(
            safest_result(MessageButtons::YesNoCancel),
            MessageResult::Cancel
        );
    }

    #[test]
    fn danger_yes_focuses_no_button_and_pressing_space_selects_no() {
        let opts = MessageBoxOptions::new(
            "Delete folder",
            "Remove \"Work\" from TaskIsland?\n\nYour files and applications are not deleted.",
        )
        .with_buttons(MessageButtons::YesNo)
        .with_kind(MessageKind::Warning)
        .with_labels("Delete", "Cancel")
        .with_danger_yes(true);

        let built = build_dialog(&opts);
        let no_id = built.no_id.expect("YesNo must have No button");
        assert_eq!(built.initial_focus, no_id);
        assert_ne!(built.initial_focus, built.yes_id);
        assert!(built.cancel_id.is_none());

        let mut host = WidgetHost::new(built.root);
        host.layout(Rect::from_xywh(0.0, 0.0, CARD_WIDTH, built.card_height));
        host.set_focus(Some(built.initial_focus), None, &ThemeColors::DARK, false);
        host.handle_event(
            Event::KeyDown {
                vk: VK_SPACE.0 as u32,
                modifiers: Modifiers::default(),
            },
            None,
            &ThemeColors::DARK,
            false,
        );
        assert_eq!(built.result.get(), MessageResult::No);
        assert!(built.done.get());
    }

    #[test]
    fn non_danger_focuses_yes_and_clicks_return_exact_answers() {
        let opts = MessageBoxOptions::new("Restore backup", "How should we restore?")
            .with_buttons(MessageButtons::YesNoCancel)
            .with_kind(MessageKind::Question)
            .with_labels("Replace", "Merge");

        let built = build_dialog(&opts);
        assert_eq!(built.initial_focus, built.yes_id);
        let no_id = built.no_id.expect("YesNoCancel has No");
        let cancel_id = built.cancel_id.expect("YesNoCancel has Cancel");

        let mut host = WidgetHost::new(built.root);
        host.layout(Rect::from_xywh(0.0, 0.0, CARD_WIDTH, built.card_height));

        click_widget(&mut host, cancel_id);
        assert_eq!(built.result.get(), MessageResult::Cancel);

        click_widget(&mut host, no_id);
        assert_eq!(built.result.get(), MessageResult::No);

        click_widget(&mut host, built.yes_id);
        assert_eq!(built.result.get(), MessageResult::Yes);

        // Enter on focused OK button resolves to Ok for Ok layout.
        let ok_opts = MessageBoxOptions::new("Done", "Saved.");
        let ok_built = build_dialog(&ok_opts);
        assert_eq!(ok_built.initial_focus, ok_built.yes_id);
        assert!(ok_built.no_id.is_none());
        let mut ok_host = WidgetHost::new(ok_built.root);
        ok_host.layout(Rect::from_xywh(0.0, 0.0, CARD_WIDTH, ok_built.card_height));
        ok_host.set_focus(
            Some(ok_built.initial_focus),
            None,
            &ThemeColors::DARK,
            false,
        );
        ok_host.handle_event(
            Event::KeyDown {
                vk: VK_RETURN.0 as u32,
                modifiers: Modifiers::default(),
            },
            None,
            &ThemeColors::DARK,
            false,
        );
        assert_eq!(ok_built.result.get(), MessageResult::Ok);
    }
}
