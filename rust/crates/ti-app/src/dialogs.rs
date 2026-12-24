//! `DialogWindow.cs`: the small themed dialogs of the Settings window (confirm, choose, list editor, delete list) and
//! the Windows file dialogs. Each runs its own message loop, so reminders, the tray and timers go on while it is open.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use ti_bridge::{Choice, FileRequest, ListRef};
use ti_ui::access::{AccessNode, Action, Tree};
use ti_ui::controls::{BoxStyle, ButtonStyle, TextBox};
use ti_ui::graphics::{Canvas, Rect};
use ti_ui::popup::{
    Kind as PopupKind, MenuEntry, MenuList, PopupEvent, Popups, Side, Spec, Surface,
};
use ti_ui::theme::Theme;
use ti_ui::widget::{
    ActionId, Constraints, Event, EventCtx, EventResponse, FocusStop, ScrollView, Size, Widget,
    WidgetHost, WidgetId,
};
use ti_ui::window::{
    CursorKind, FramedWindow, MouseButton, WindowContext, WindowHandler, WindowOptions,
};
use ti_win::desktop;
use ti_win::message_window::handle_one_message;
use ti_win::shell::dialogs::{
    FileFilter, OpenDialogOptions, SaveDialogOptions, pick_open_paths, pick_save_path,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_CLOSE, WS_CAPTION, WS_EX_DLGMODALFRAME, WS_SYSMENU,
};

use crate::settings::widgets::{Act, Control, Data, Kind, Label, Shared, Tone, forward};

/// The width inside the frame of the XAML's 440 wide window.
const CLIENT: f32 = 424.0;
/// `Margin="22,20,22,18"`.
const LEFT: f32 = 22.0;
const TOP: f32 = 20.0;
const BOTTOM: f32 = 18.0;
const INNER: f32 = CLIENT - 2.0 * LEFT;
/// `TodoList.Palette`.
const PALETTE: [&str; 8] = [
    "#1E90FF", "#A970FF", "#22C1C3", "#3DDC84", "#FFB020", "#FF7A45", "#FF5CA8", "#8C97A8",
];
/// `TodoList.MaxNameLength`.
const MAX_NAME: usize = 40;

thread_local! {
    /// The Settings window the dialogs belong to, and the theme.
    static OWNER: Cell<isize> = const { Cell::new(0) };
    static THEME: RefCell<Option<Theme>> = const { RefCell::new(None) };
}

/// Told by the program whenever the Settings window or the theme changes. 0: no window.
pub fn set_context(owner: isize, theme: Theme) {
    OWNER.set(owner);
    THEME.set(Some(theme));
}

fn owner() -> Option<HWND> {
    let raw = OWNER.get();
    (raw != 0).then_some(HWND(raw as *mut _))
}

// ---- the column of a dialog ----

struct Item {
    widget: Box<dyn Widget>,
    /// Room above it.
    gap: f32,
    /// At the right edge (the buttons).
    right: bool,
    size: Size,
}

/// The `StackPanel` of a dialog. Its parts can be swapped while it is open; the text box stays as it is.
struct Column {
    id: WidgetId,
    items: Vec<Item>,
    bounds: Rect,
}

impl Column {
    fn push(&mut self, widget: Box<dyn Widget>, gap: f32, right: bool) -> usize {
        self.items.push(Item {
            widget,
            gap,
            right,
            size: Size::new(0.0, 0.0),
        });
        self.items.len() - 1
    }

    fn set(&mut self, index: usize, widget: Box<dyn Widget>) {
        if let Some(item) = self.items.get_mut(index) {
            item.widget = widget;
        }
    }

    fn text_of(&self, index: usize) -> Option<&str> {
        let item = self.items.get(index)?;
        item.widget
            .as_any()
            .downcast_ref::<TextBox>()
            .map(TextBox::text)
    }
}

impl Widget for Column {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn measure(&mut self, constraints: Constraints) -> Size {
        let mut height = TOP + BOTTOM;
        for item in &mut self.items {
            item.size = item.widget.measure(Constraints {
                min_width: 0.0,
                min_height: 0.0,
                max_width: INNER,
                max_height: f32::INFINITY,
            });
            if item.size.height > 0.0 {
                height += item.gap + item.size.height;
            }
        }
        constraints.constrain(Size::new(CLIENT, height))
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let mut y = bounds.top + TOP;
        for item in &mut self.items {
            if item.size.height <= 0.0 {
                item.widget.arrange(Rect::new(LEFT, y, LEFT, y));
                continue;
            }
            y += item.gap;
            let (left, width) = if item.right {
                (LEFT + INNER - item.size.width, item.size.width)
            } else {
                (LEFT, INNER)
            };
            item.widget
                .arrange(Rect::from_xywh(left, y, width, item.size.height));
            y += item.size.height;
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, ctx: &mut ti_ui::widget::PaintCtx<'_, '_>) {
        for item in &self.items {
            item.widget.paint(ctx);
        }
    }

    fn access(&self, out: &mut Vec<AccessNode>) {
        for item in &self.items {
            item.widget.access(out);
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.items
            .iter()
            .filter(|i| i.widget.bounds().contains(x, y))
            .find_map(|i| i.widget.hit_test(x, y))
    }

    fn cursor(&self, x: f32, y: f32) -> CursorKind {
        self.items
            .iter()
            .find(|i| i.widget.bounds().contains(x, y))
            .map_or(CursorKind::Arrow, |i| i.widget.cursor(x, y))
    }

    fn tooltip(&self, x: f32, y: f32) -> Option<&str> {
        self.items
            .iter()
            .find(|i| i.widget.bounds().contains(x, y))
            .and_then(|i| i.widget.tooltip(x, y))
    }

    fn collect_focusable(&self, out: &mut Vec<FocusStop>) {
        for item in &self.items {
            item.widget.collect_focusable(out);
        }
    }

    fn on_event(&mut self, event: &Event, ctx: &mut EventCtx<'_>) -> EventResponse {
        for item in &mut self.items {
            let response = forward(item.widget.as_mut(), event, ctx);
            if response != EventResponse::IGNORED {
                return response;
            }
        }
        EventResponse::IGNORED
    }

    fn dispatch_to(
        &mut self,
        target: WidgetId,
        event: &Event,
        ctx: &mut EventCtx<'_>,
    ) -> Option<EventResponse> {
        self.items
            .iter_mut()
            .find_map(|i| i.widget.dispatch_to(target, event, ctx))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// ---- the window ----

/// What the window hands to the loop.
#[derive(Default)]
struct Inbox {
    /// Esc or ✕.
    cancel: bool,
    /// Enter outside a button.
    enter: bool,
    /// Keys and characters while a drop-down is open.
    keys: Vec<(bool, u32)>,
    popup_open: bool,
    /// The tooltip that should show.
    tip: Option<String>,
}

struct View {
    host: WidgetHost,
    theme: Theme,
    inbox: Rc<RefCell<Inbox>>,
    buttons: Vec<WidgetId>,
    /// Screen pixels per unit, for the places a screen reader is told.
    scale: f32,
}

impl View {
    fn layout(&mut self) {
        let height = self.host.root_mut().measure(Constraints::UNBOUNDED).height;
        self.host.layout(Rect::from_xywh(0.0, 0.0, CLIENT, height));
    }

    fn send(&mut self, ctx: &WindowContext, event: Event) {
        self.host.handle_event(event, Some(ctx), &self.theme);
        self.inbox.borrow_mut().tip = self
            .host
            .tooltip_visible()
            .then(|| self.host.tooltip_text().map(str::to_owned))
            .flatten();
        ctx.invalidate();
    }

    fn button(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32, down: bool) {
        let modifiers = ctx.modifiers();
        let event = if down {
            Event::MouseDown {
                button,
                x,
                y,
                modifiers,
            }
        } else {
            Event::MouseUp {
                button,
                x,
                y,
                modifiers,
            }
        };
        self.send(ctx, event);
    }
}

impl WindowHandler for View {
    fn dpi_changed(&mut self, _ctx: &WindowContext, dpi: u32) {
        self.scale = dpi as f32 / 96.0;
    }

    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        let (width, height) = canvas.size_dips();
        canvas.fill_rect(Rect::from_xywh(0.0, 0.0, width, height), self.theme.surface);
        self.layout();
        self.host.paint(canvas, &self.theme);
    }

    fn mouse_move(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        self.send(ctx, Event::MouseMove { x, y });
    }

    fn mouse_leave(&mut self, ctx: &WindowContext) {
        self.send(ctx, Event::MouseLeave);
    }

    fn mouse_down(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        self.button(ctx, button, x, y, true);
    }

    fn mouse_up(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        self.button(ctx, button, x, y, false);
    }

    fn mouse_double_click(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        self.button(ctx, button, x, y, true);
    }

    fn mouse_wheel(&mut self, ctx: &WindowContext, delta: i32, x: f32, y: f32) {
        self.send(ctx, Event::MouseWheel { delta, x, y });
    }

    fn key_down(&mut self, ctx: &WindowContext, vk: u32) {
        if self.inbox.borrow().popup_open {
            self.inbox.borrow_mut().keys.push((false, vk));
            return;
        }
        match vk {
            0x1B => self.inbox.borrow_mut().cancel = true,
            // Enter presses the focused button, otherwise the default one.
            0x0D if !self
                .host
                .focused()
                .is_some_and(|f| self.buttons.contains(&f)) =>
            {
                self.inbox.borrow_mut().enter = true;
            }
            _ => {
                let modifiers = ctx.modifiers();
                self.send(ctx, Event::KeyDown { vk, modifiers });
            }
        }
    }

    fn char_input(&mut self, ctx: &WindowContext, ch: char) {
        if self.inbox.borrow().popup_open {
            self.inbox.borrow_mut().keys.push((true, ch as u32));
            return;
        }
        self.send(ctx, Event::Char(ch));
    }

    fn timer(&mut self, ctx: &WindowContext, id: usize) {
        self.send(ctx, Event::Timer(id));
    }

    fn cursor_at(&self, x: f32, y: f32) -> CursorKind {
        self.host.cursor_at(x, y)
    }

    fn raw_message(
        &mut self,
        _ctx: &WindowContext,
        msg: u32,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Option<LRESULT> {
        match msg {
            WM_CLOSE => self.inbox.borrow_mut().cancel = true,
            // The loop reads the drop-down's news after every message.
            ti_ui::popup::WM_POPUP => {}
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn accessibility(&mut self) -> Option<Tree> {
        let mut nodes = Vec::new();
        self.host.root().access(&mut nodes);
        if let Some(focused) = self.host.focused()
            && let Some(node) = nodes.iter_mut().find(|n| n.id == focused)
        {
            node.focused = true;
        }
        Some(Tree {
            name: String::new(),
            nodes,
            scale: self.scale,
        })
    }

    fn access_action(
        &mut self,
        ctx: &WindowContext,
        id: WidgetId,
        action: Action,
        value: Option<String>,
    ) {
        self.host
            .access_action(id, action, value.as_deref(), Some(ctx), &self.theme);
        ctx.invalidate();
    }
}

// ---- the dialogs ----

/// A button: its text, its look, and whether it is the default.
type Button = (String, ButtonStyle);

enum Body {
    None,
    List { name: String, color: String },
    Delete { count: i32, lists: Vec<ListRef> },
}

struct Dialog {
    title: String,
    message: String,
    body: Body,
    buttons: Vec<Button>,
}

/// What came of a dialog: the button pressed (none: Esc or ✕) and what was entered.
#[derive(Default)]
struct Outcome {
    index: Option<usize>,
    name: String,
    color: String,
    move_to: Option<i64>,
}

/// Where the changing parts of a dialog are.
#[derive(Default)]
struct Parts {
    name: Option<usize>,
    error: Option<usize>,
    combo: Option<usize>,
}

fn label(text: impl Into<String>, tone: Tone, theme: &Theme) -> Box<dyn Widget> {
    Box::new(Label::new(text, tone, theme))
}

fn combo(data: &Data, lists: &[ListRef], target: usize, enabled: bool) -> Box<dyn Widget> {
    let text = lists
        .get(target)
        .map(|l| l.name.clone())
        .unwrap_or_default();
    let control = Control::new(
        data,
        "target",
        Kind::Combo {
            key: "target",
            text,
        },
        "Move to",
    )
    .enabled_if(enabled);
    // `Margin="22,0,0,12"`, left aligned.
    let mut line = ti_ui::widget::Stack::horizontal().with_padding(ti_ui::widget::Edges {
        left: 22.0,
        top: 0.0,
        right: 0.0,
        bottom: 12.0,
    });
    line.push(Box::new(control));
    Box::new(line)
}

fn build(dialog: &Dialog, data: &Data, theme: &Theme) -> (Column, Parts, Vec<WidgetId>) {
    let mut column = Column {
        id: WidgetId::next(),
        items: Vec::new(),
        bounds: Rect::default(),
    };
    let mut parts = Parts::default();
    column.push(label(&dialog.title, Tone::Title, theme), 0.0, false);
    if !dialog.message.is_empty() {
        column.push(label(&dialog.message, Tone::Message, theme), 8.0, false);
    }
    match &dialog.body {
        Body::None => {}
        Body::List { name, .. } => {
            let field = TextBox::new(BoxStyle::Field, "List name", name.clone())
                .hint("List name")
                .max_units(MAX_NAME);
            parts.name = Some(column.push(Box::new(field), 14.0, false));
            let mut swatches = ti_ui::widget::Stack::horizontal().with_spacing(8.0);
            for hex in PALETTE {
                swatches.push(Box::new(Control::new(
                    data,
                    hex,
                    Kind::Swatch {
                        hex: hex.to_owned(),
                        color: crate::panel::colour(hex),
                    },
                    format!("Colour {hex}"),
                )));
            }
            column.push(Box::new(swatches), 12.0, false);
            parts.error = Some(column.push(label("", Tone::Warn, theme), 6.0, false));
        }
        Body::Delete { count, lists } if *count > 0 => {
            let tasks = tasks(*count);
            let moving = Control::new(
                data,
                "move",
                Kind::Radio {
                    moves: true,
                    danger: false,
                },
                format!("Move its {tasks} to another list"),
            );
            column.push(Box::new(moving), 14.0, false);
            parts.combo = Some(column.push(combo(data, lists, 0, true), 6.0, false));
            let deleting = Control::new(
                data,
                "delete",
                Kind::Radio {
                    moves: false,
                    danger: true,
                },
                format!("Delete the list and its {tasks}"),
            );
            column.push(Box::new(deleting), 0.0, false);
        }
        Body::Delete { .. } => {}
    }
    let mut row = ti_ui::widget::Stack::horizontal().with_spacing(8.0);
    let mut ids = Vec::new();
    for (i, (text, style)) in dialog.buttons.iter().enumerate() {
        let button = Control::new(
            data,
            &format!("button{i}"),
            Kind::Push {
                label: text.clone(),
                style: *style,
                act: Act::Press(i),
            },
            text.clone(),
        );
        ids.push(button.id());
        row.push(Box::new(button));
    }
    column.push(Box::new(row), 20.0, true);
    (column, parts, ids)
}

fn tasks(count: i32) -> String {
    if count == 1 {
        "1 task".to_owned()
    } else {
        format!("{count} tasks")
    }
}

/// Shows the dialog and waits for its answer. `check` says what is wrong with a list name.
fn run(dialog: Dialog, check: &dyn Fn(&str) -> Option<String>) -> Outcome {
    let theme = THEME.with_borrow(|t| *t).unwrap_or_else(Theme::dark);
    let data: Data = Rc::new(RefCell::new(Shared {
        move_tasks: true,
        ..Shared::default()
    }));
    if let Body::List { color, .. } = &dialog.body {
        data.borrow_mut().picked.clone_from(color);
    }
    let (column, parts, buttons) = build(&dialog, &data, &theme);
    let inbox = Rc::new(RefCell::new(Inbox::default()));
    let mut view = View {
        host: WidgetHost::new(Box::new(column)),
        theme,
        inbox: inbox.clone(),
        buttons,
        scale: 1.0,
    };
    view.layout();
    let height = view.host.root_mut().measure(Constraints::UNBOUNDED).height;
    let options = WindowOptions {
        style: WS_CAPTION | WS_SYSMENU,
        ex_style: WS_EX_DLGMODALFRAME,
        owner: owner(),
        class: Some("TaskIsland.Dialog"),
        ..WindowOptions::new(&dialog.title, 0, 0, CLIENT, height)
    };
    let Ok(window) = FramedWindow::new(options, view) else {
        return Outcome::default();
    };
    window.enable_access();
    desktop::set_dark_title(window.hwnd(), !theme.light);
    let scale = window.dpi() as f32 / 96.0;
    desktop::fit_client(
        window.hwnd(),
        owner(),
        (CLIENT * scale).round() as i32,
        (height * scale).round() as i32,
    );
    window.with_handler::<View, _>(|v| v.scale = scale);
    // The name has the keyboard and is selected; otherwise no button does, so Enter never deletes.
    if let Some(index) = parts.name {
        window.with_handler::<View, _>(|v| {
            let field = v
                .host
                .root_mut()
                .as_any_mut()
                .downcast_mut::<Column>()
                .and_then(|c| c.items[index].widget.as_any_mut().downcast_mut::<TextBox>());
            if let Some(field) = field {
                field.select_all();
                let id = field.id();
                v.host.set_focus(Some(id), None, &v.theme);
            }
        });
    }
    window.show();
    // The whole program waits for the answer: the Settings window and the island with it.
    let locked = desktop::lock_others(window.hwnd());

    let mut popups = Popups::new(window.hwnd());
    let mut outcome = Outcome::default();
    let mut target = 0usize;
    let mut typed = match &dialog.body {
        Body::List { name, .. } => name.clone(),
        _ => String::new(),
    };
    let default = dialog
        .buttons
        .iter()
        .position(|b| b.1 == ButtonStyle::PrimaryText);
    let mut tip: Option<String> = None;
    let mut going = true;
    while going {
        // The program is ending: the answer is "no".
        if !handle_one_message() {
            break;
        }
        let (cancel, enter, keys, wanted) = {
            let mut inbox = inbox.borrow_mut();
            (
                std::mem::take(&mut inbox.cancel),
                std::mem::take(&mut inbox.enter),
                std::mem::take(&mut inbox.keys),
                inbox.tip.clone(),
            )
        };
        for (is_char, code) in keys {
            if !is_char {
                popups.key(code);
            } else if let Some(c) = char::from_u32(code) {
                popups.char(c);
            }
        }
        for event in popups.events() {
            if let (PopupEvent::Clicked(action), Body::Delete { lists, .. }) = (event, &dialog.body)
            {
                target = action.0 as usize;
                replace(&window, parts.combo, combo(&data, lists, target, true));
                popups.close();
                window.invalidate();
                window.update_access();
            }
        }
        inbox.borrow_mut().popup_open = popups.is_open();
        if wanted != tip {
            tip = wanted;
            match &tip {
                Some(text) => {
                    let (x, y) = desktop::pointer();
                    let _ = popups.tooltip(text, x, y, &theme);
                }
                None => popups.hide_tooltip(),
            }
        }
        if let Some(index) = parts.name {
            let now = window
                .with_handler::<View, _>(|v| {
                    v.host
                        .root()
                        .as_any()
                        .downcast_ref::<Column>()
                        .and_then(|c| c.text_of(index))
                        .map(str::to_owned)
                })
                .flatten()
                .unwrap_or_default();
            if now != typed {
                typed = now;
                let said = check(typed.trim()).unwrap_or_default();
                replace(&window, parts.error, label(said, Tone::Warn, &theme));
                refit(&window, scale);
                window.invalidate();
                window.update_access();
            }
        }
        let mut press = None;
        let acts = std::mem::take(&mut data.borrow_mut().acts);
        // Painted again only when something changed: a paint message waiting all the time would keep the timers
        // (and with them the reminders) from ever arriving.
        let changed = !acts.is_empty();
        for act in acts {
            match act {
                Act::Press(i) => press = Some(i),
                Act::Pick(hex) => {
                    data.borrow_mut().picked = hex;
                }
                Act::Choose(moves) => {
                    data.borrow_mut().move_tasks = moves;
                    if let Body::Delete { lists, .. } = &dialog.body {
                        replace(&window, parts.combo, combo(&data, lists, target, moves));
                    }
                }
                Act::Combo(_, place) => {
                    if let Body::Delete { lists, .. } = &dialog.body {
                        open(&window, &mut popups, lists, target, place, &theme);
                        inbox.borrow_mut().popup_open = popups.is_open();
                    }
                }
                _ => {}
            }
        }
        if enter {
            press = default;
        }
        if cancel {
            going = false;
        } else if let Some(index) = press {
            // Every button but the first of two or more confirms; the list editor checks the name first.
            let confirms = dialog.buttons[index].0 != "Cancel";
            if let (true, Some(_)) = (confirms, parts.name)
                && let Some(wrong) = check(typed.trim())
            {
                replace(&window, parts.error, label(wrong, Tone::Warn, &theme));
                refit(&window, scale);
                window.invalidate();
                window.update_access();
            } else {
                outcome.index = Some(index);
                going = false;
            }
        }
        if changed {
            window.invalidate();
            window.update_access();
        }
    }
    #[cfg(debug_assertions)]
    picture(&window);
    popups.close();
    for at in locked {
        desktop::set_enabled(at, true);
    }
    drop(popups);
    drop(window);
    if let Some(at) = owner() {
        desktop::activate(at);
    }
    outcome.name = typed.trim().to_owned();
    outcome.color = data.borrow().picked.clone();
    if let Body::Delete { count, lists } = &dialog.body
        && *count > 0
        && data.borrow().move_tasks
    {
        outcome.move_to = lists.get(target).map(|l| l.id);
    }
    outcome
}

/// Test builds: with `TASKISLAND_DIALOG_SHOTS` set to a folder, each dialog leaves its last picture there.
#[cfg(debug_assertions)]
fn picture(window: &FramedWindow) {
    thread_local!(static TAKEN: Cell<u32> = const { Cell::new(0) });
    let Some(folder) = std::env::var_os("TASKISLAND_DIALOG_SHOTS") else {
        return;
    };
    let _ = window.redraw_now();
    if let Some((width, height, pixels)) = window.pixels() {
        TAKEN.set(TAKEN.get() + 1);
        let path = PathBuf::from(folder).join(format!(
            "dialog-{}-{}.png",
            std::process::id(),
            TAKEN.get()
        ));
        let _ = crate::snap::save(&path, width, height, pixels);
    }
}

fn replace(window: &FramedWindow, index: Option<usize>, widget: Box<dyn Widget>) {
    let Some(index) = index else { return };
    window.with_handler::<View, _>(|v| {
        if let Some(column) = v.host.root_mut().as_any_mut().downcast_mut::<Column>() {
            column.set(index, widget);
        }
        v.layout();
    });
}

/// The dialog is as high as what is in it (`SizeToContent="Height"`).
fn refit(window: &FramedWindow, scale: f32) {
    let height = window
        .with_handler::<View, _>(|v| v.host.root_mut().measure(Constraints::UNBOUNDED).height);
    if let Some(height) = height {
        desktop::resize_client(
            window.hwnd(),
            (CLIENT * scale).round() as i32,
            (height * scale).round() as i32,
        );
    }
}

fn open(
    window: &FramedWindow,
    popups: &mut Popups,
    lists: &[ListRef],
    target: usize,
    place: Rect,
    theme: &Theme,
) {
    let entries = lists.iter().enumerate().map(|(i, list)| {
        let entry = MenuEntry::new(ActionId(i as u32), list.name.as_str());
        Some(entry.current_if(i == target))
    });
    let menu: Box<dyn Widget> = Box::new(MenuList::new(entries));
    let content = Box::new(ScrollView::new(menu).with_max_height(256.0));
    let scale = window.dpi() as f32 / 96.0;
    let (x, y) = desktop::client_origin(window.hwnd());
    let px = |v: f32| (v * scale).round() as i32;
    let anchor = ti_win::PixelRect::new(
        x + px(place.left),
        y + px(place.top),
        px(place.width()),
        px(place.height()),
    );
    let spec = Spec {
        content,
        anchor,
        side: Side::Below { gap: px(4.0) },
        surface: Surface::MENU,
        kind: PopupKind::Menu,
        width: Some(place.width()),
    };
    let _ = popups.open(spec, theme);
}

fn plain(text: &str) -> Button {
    (text.to_owned(), ButtonStyle::Text)
}

fn no_check(_: &str) -> Option<String> {
    None
}

/// True when the confirm button was pressed.
pub fn confirm(title: String, message: String, button: String, danger: bool) -> bool {
    let style = if danger {
        ButtonStyle::DangerText
    } else {
        ButtonStyle::PrimaryText
    };
    let dialog = Dialog {
        title,
        message,
        body: Body::None,
        buttons: vec![plain("Cancel"), (button, style)],
    };
    run(dialog, &no_check).index == Some(1)
}

pub fn info(title: String, message: String) {
    let dialog = Dialog {
        title,
        message,
        body: Body::None,
        buttons: vec![("OK".to_owned(), ButtonStyle::PrimaryText)],
    };
    run(dialog, &no_check);
}

/// The index of the chosen button; -1 for Cancel, Esc and ✕.
pub fn choose(title: String, message: String, choices: Vec<Choice>) -> i32 {
    let mut buttons: Vec<Button> = choices
        .into_iter()
        .map(|c| {
            let style = match c.kind.as_str() {
                "Primary" => ButtonStyle::PrimaryText,
                "Danger" => ButtonStyle::DangerText,
                _ => ButtonStyle::Text,
            };
            (c.text, style)
        })
        .collect();
    let cancel = buttons.len();
    buttons.push(plain("Cancel"));
    let dialog = Dialog {
        title,
        message,
        body: Body::None,
        buttons,
    };
    match run(dialog, &no_check).index {
        Some(i) if i < cancel => i as i32,
        _ => -1,
    }
}

/// Name and colour of a list, or none when cancelled.
pub fn edit_list(
    title: String,
    button: String,
    name: String,
    color: String,
    check: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, String)> {
    let dialog = Dialog {
        title,
        message: String::new(),
        body: Body::List { name, color },
        buttons: vec![plain("Cancel"), (button, ButtonStyle::PrimaryText)],
    };
    let outcome = run(dialog, check);
    (outcome.index == Some(1)).then_some((outcome.name, outcome.color))
}

/// Whether to delete the list, and the list its tasks move to (none: they are deleted too).
pub fn delete_list(name: &str, count: i32, lists: Vec<ListRef>) -> (bool, Option<i64>) {
    let message = if count == 0 {
        "The list is empty. A backup of your data is made first."
    } else {
        "A backup of your data is made first, because this can't be undone with the Undo bar."
    };
    let dialog = Dialog {
        title: format!("Delete \"{name}\"?"),
        message: message.to_owned(),
        body: Body::Delete { count, lists },
        buttons: vec![
            plain("Cancel"),
            ("Delete list".to_owned(), ButtonStyle::DangerText),
        ],
    };
    let outcome = run(dialog, &no_check);
    let yes = outcome.index == Some(1);
    (yes, outcome.move_to.filter(|_| yes))
}

fn filters(request: &FileRequest) -> Vec<FileFilter> {
    let mut parts = request.filter.split('|');
    let mut filters = Vec::new();
    while let (Some(name), Some(spec)) = (parts.next(), parts.next()) {
        filters.push(FileFilter::new(name, spec));
    }
    filters
}

fn folder(request: &FileRequest) -> Option<PathBuf> {
    (!request.folder.is_empty()).then(|| PathBuf::from(&request.folder))
}

pub fn open_file(request: &FileRequest) -> Option<String> {
    let options = OpenDialogOptions {
        title: request.title.clone(),
        filters: filters(request),
        initial_dir: folder(request),
        ..Default::default()
    };
    let path = pick_open_paths(owner(), &options)
        .ok()?
        .into_iter()
        .next()?;
    Some(path.to_string_lossy().into_owned())
}

pub fn save_file(request: &FileRequest) -> Option<String> {
    let text = |s: &String| (!s.is_empty()).then(|| s.clone());
    let options = SaveDialogOptions {
        title: request.title.clone(),
        filters: filters(request),
        default_extension: text(&request.ext).map(|e| e.trim_start_matches('.').to_owned()),
        default_file_name: text(&request.name),
        initial_dir: folder(request),
    };
    let path = pick_save_path(owner(), &options).ok()??;
    Some(path.to_string_lossy().into_owned())
}
