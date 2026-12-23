//! `--demo gallery`: every control in every state, to hold beside the C# pictures. The states come from real mouse
//! and key events. Escape closes the window; `--snap` saves the picture instead.

use ti_ui::controls::{
    BoxStyle, Button, ButtonStyle, DayKind, Part, PriorityChip, RoundCheck, TextBox, draw_ring,
};
use ti_ui::graphics::{Canvas, Color, OffscreenSurface, Rect};
use ti_ui::popup::{Calendar, Date, MenuEntry, MenuList, Surface, TipText};
use ti_ui::text::TextStyle;
use ti_ui::theme::Theme;
use ti_ui::widget::{
    ActionId, Constraints, Event, RowSource, ScrollRow, ScrollView, Stack, VirtualList, Widget,
    WidgetHost,
};
use ti_ui::window::{
    LayeredWindow, Modifiers, MouseButton, WindowContext, WindowHandler, WindowOptions,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostQuitMessage, TranslateMessage, WS_EX_TOOLWINDOW,
    WS_POPUP,
};
use windows::core::Result;

use crate::options::Options;
use crate::snap;

const SIZE: (f32, f32) = (1000.0, 740.0);
const NONE: ActionId = ActionId(0);

#[derive(Clone, Copy, PartialEq)]
enum As {
    Rest,
    Hover,
    Pressed,
    /// Reached with Tab, so the ring shows.
    Focus,
    /// The first arrow key of a menu.
    Down,
}

struct Cell {
    host: WidgetHost,
    /// A card behind the widget: the pop-up's, or the island's black for pills.
    card: Option<(Rect, f32, Color)>,
}

struct Gallery {
    theme: Theme,
    cells: Vec<Cell>,
    labels: Vec<(Rect, &'static str)>,
    /// The cell that gets the keys.
    active: usize,
}

struct Rows(Vec<usize>);

impl RowSource<usize> for Rows {
    fn keys(&self) -> &[usize] {
        &self.0
    }

    fn build(&mut self, key: usize) -> Box<dyn Widget> {
        Box::new(
            Button::new(ButtonStyle::ListMenuItem, NONE).label(format!("Virtual row {}", key + 1)),
        )
    }
}

impl Gallery {
    /// Puts a widget at `(x, y)`, at its own size unless `size` says one.
    fn add(
        &mut self,
        at: (f32, f32),
        size: (Option<f32>, Option<f32>),
        state: As,
        widget: Box<dyn Widget>,
    ) -> Rect {
        let mut host = WidgetHost::new(widget);
        let natural = host.measure(Constraints {
            max_width: size.0.unwrap_or(f32::INFINITY),
            max_height: size.1.unwrap_or(f32::INFINITY),
            ..Constraints::UNBOUNDED
        });
        let bounds = Rect::from_xywh(
            at.0,
            at.1,
            size.0.unwrap_or(natural.width),
            size.1.unwrap_or(natural.height),
        );
        host.layout(bounds);
        let (x, y) = (
            (bounds.left + bounds.right) / 2.0,
            (bounds.top + bounds.bottom) / 2.0,
        );
        let key = |vk| Event::KeyDown {
            vk,
            modifiers: Modifiers::default(),
        };
        let mut send = |event| {
            host.handle_event(event, None, &self.theme);
        };
        match state {
            As::Rest => {}
            As::Hover => send(Event::MouseMove { x, y }),
            As::Pressed => {
                send(Event::MouseMove { x, y });
                send(Event::MouseDown {
                    button: MouseButton::Left,
                    x,
                    y,
                    modifiers: Modifiers::default(),
                });
            }
            As::Focus => send(key(0x09)),
            As::Down => {
                send(key(0x09));
                send(key(0x28));
            }
        }
        self.cells.push(Cell { host, card: None });
        bounds
    }

    /// A widget inside a pop-up's card.
    fn card(&mut self, at: (f32, f32), surface: Surface, state: As, widget: Box<dyn Widget>) {
        let (ix, iy) = surface.inset();
        let inner = self.add((at.0 + ix, at.1 + iy), (None, None), state, widget);
        let card = Rect::new(at.0, at.1, inner.right + ix, inner.bottom + iy);
        let cell = self.cells.last_mut().expect("just added");
        cell.card = Some((card, surface.radius, self.theme.surface));
    }

    fn label(&mut self, x: f32, y: f32, text: &'static str) {
        self.labels.push((Rect::from_xywh(x, y, 110.0, 30.0), text));
    }

    fn build(theme: Theme) -> Self {
        let mut g = Self {
            theme,
            cells: Vec::new(),
            labels: Vec::new(),
            active: 0,
        };
        g.buttons();
        g.lists_and_checks();
        g.boxes();
        g.scrolling();
        g.pop_ups();
        g
    }

    fn buttons(&mut self) {
        let states = [As::Rest, As::Hover, As::Pressed, As::Focus];
        for (i, name) in ["rest", "hover", "pressed", "keyboard", "disabled"]
            .into_iter()
            .enumerate()
        {
            self.label(130.0 + 90.0 * i as f32, 0.0, name);
        }
        let rows: [(&str, ButtonStyle, &str); 6] = [
            ("Icon", ButtonStyle::Icon, "\u{E712}"),
            ("Small icon", ButtonStyle::SmallIcon, "\u{E711}"),
            ("Text", ButtonStyle::Text, "Cancel"),
            ("Primary", ButtonStyle::PrimaryText, "Save"),
            ("Danger", ButtonStyle::DangerText, "Delete"),
            ("Link", ButtonStyle::Link, "Clear"),
        ];
        for (r, (name, style, content)) in rows.into_iter().enumerate() {
            let y = 30.0 + 40.0 * r as f32;
            self.label(12.0, y, name);
            for i in 0..5 {
                let b = Button::new(style, NONE).enabled_if(i < 4);
                let first = content.chars().next().unwrap_or(' ');
                let b = if content.chars().count() == 1 {
                    b.icon(first)
                } else {
                    b.label(content)
                };
                let state = states.get(i).copied().unwrap_or(As::Rest);
                self.add(
                    (130.0 + 90.0 * i as f32, y),
                    (None, None),
                    state,
                    Box::new(b),
                );
            }
        }
        self.label(12.0, 270.0, "Round");
        for (i, state) in states.into_iter().enumerate() {
            let b = Button::new(ButtonStyle::PrimaryRound, NONE).icon('\u{E72A}');
            self.add(
                (130.0 + 90.0 * i as f32, 270.0),
                (None, None),
                state,
                Box::new(b),
            );
        }
        self.label(12.0, 312.0, "Island pills");
        let pills = [
            (ButtonStyle::Pill, As::Rest),
            (ButtonStyle::Pill, As::Hover),
            (ButtonStyle::PillPrimary, As::Rest),
            (ButtonStyle::PillPrimary, As::Hover),
        ];
        for (i, (style, state)) in pills.into_iter().enumerate() {
            let at = (130.0 + 90.0 * i as f32, 314.0);
            let b = Button::new(style, NONE).label("10 min");
            let bounds = self.add(at, (None, None), state, Box::new(b));
            let black = Color::from_rgb8(0x0B, 0x0B, 0x0F);
            let card = Rect::new(
                bounds.left - 4.0,
                bounds.top - 4.0,
                bounds.right + 4.0,
                bounds.bottom + 4.0,
            );
            self.cells.last_mut().expect("just added").card = Some((card, 19.0, black));
        }
        self.label(12.0, 350.0, "Choice chips");
        let chips = [
            (false, As::Rest),
            (false, As::Hover),
            (true, As::Rest),
            (true, As::Focus),
        ];
        for (i, (on, state)) in chips.into_iter().enumerate() {
            let b = Button::new(ButtonStyle::ChoiceChip, NONE)
                .label("High")
                .selected(on);
            self.add(
                (130.0 + 90.0 * i as f32, 350.0),
                (None, None),
                state,
                Box::new(b),
            );
        }
        self.label(12.0, 386.0, "Segments");
        for (i, (on, state)) in chips.into_iter().take(3).enumerate() {
            let b = Button::new(ButtonStyle::Segment, NONE)
                .label("Active")
                .selected(on);
            self.add(
                (130.0 + 90.0 * i as f32, 386.0),
                (Some(76.0), None),
                state,
                Box::new(b),
            );
        }
    }

    fn lists_and_checks(&mut self) {
        let blue = Color::from_rgb8(30, 144, 255);
        let parts = || {
            vec![
                Part::Dot {
                    color: blue,
                    size: 8.0,
                    gap: 7.0,
                },
                Part::Text {
                    text: "Personal".into(),
                    secondary: false,
                    gap: 5.0,
                    max_width: f32::INFINITY,
                    fill: false,
                },
                Part::Text {
                    text: "3".into(),
                    secondary: true,
                    gap: 0.0,
                    max_width: f32::INFINITY,
                    fill: false,
                },
            ]
        };
        let states = [
            (false, As::Rest),
            (false, As::Hover),
            (true, As::Rest),
            (true, As::Focus),
        ];
        self.label(12.0, 426.0, "List chips");
        for (i, (on, state)) in states.into_iter().enumerate() {
            let b = Button::new(ButtonStyle::ListChip, NONE)
                .parts(parts())
                .colors(blue, blue.with_alpha8(0x33))
                .selected(on);
            self.add(
                (130.0 + 105.0 * i as f32, 426.0),
                (None, None),
                state,
                Box::new(b),
            );
        }
        self.label(12.0, 462.0, "Drop-down");
        for (i, (on, state)) in states.into_iter().take(3).enumerate() {
            let style = if i == 0 {
                ButtonStyle::ListDropdown
            } else {
                ButtonStyle::ListMenuItem
            };
            let b = Button::new(style, NONE)
                .parts(parts())
                .colors(blue, blue.with_alpha8(0x33))
                .selected(on);
            self.add(
                (130.0 + 140.0 * i as f32, 462.0),
                (Some(130.0), None),
                state,
                Box::new(b),
            );
        }
        self.label(12.0, 502.0, "Swatches");
        let colours = [
            blue,
            Color::from_rgb8(168, 108, 255),
            Color::from_rgb8(32, 190, 190),
        ];
        for (i, colour) in colours.into_iter().enumerate() {
            let b = Button::new(ButtonStyle::Swatch, NONE)
                .name("Colour")
                .colors(colour, colour)
                .selected(i == 0);
            self.add(
                (130.0 + 36.0 * i as f32, 502.0),
                (None, None),
                As::Rest,
                Box::new(b),
            );
        }
        let days = [
            DayKind::Normal,
            DayKind::Other,
            DayKind::Today,
            DayKind::Selected,
        ];
        for (i, kind) in days.into_iter().enumerate() {
            let b = Button::new(ButtonStyle::Day, NONE).label("23").day(kind);
            self.add(
                (260.0 + 40.0 * i as f32, 501.0),
                (None, None),
                As::Rest,
                Box::new(b),
            );
        }
        self.label(12.0, 540.0, "Check circles");
        let checks = [
            (false, As::Rest),
            (false, As::Hover),
            (false, As::Focus),
            (true, As::Rest),
        ];
        for (i, (on, state)) in checks.into_iter().enumerate() {
            let c = RoundCheck::new(NONE, on, "Done");
            self.add(
                (130.0 + 40.0 * i as f32, 544.0),
                (None, None),
                state,
                Box::new(c),
            );
        }
        for (i, priority) in ["High", "Medium", "Low"].into_iter().enumerate() {
            let chip = PriorityChip::new(priority);
            self.add(
                (300.0 + 82.0 * i as f32, 542.0),
                (None, None),
                As::Rest,
                Box::new(chip),
            );
        }
    }

    fn boxes(&mut self) {
        let x = 610.0;
        let field =
            |text: &str| TextBox::new(BoxStyle::Field, "Field", text).hint("Add notes (optional)");
        self.add(
            (x, 12.0),
            (Some(180.0), None),
            As::Rest,
            Box::new(field("")),
        );
        self.add(
            (x + 190.0, 12.0),
            (Some(180.0), None),
            As::Rest,
            Box::new(field("Renew car insurance")),
        );
        let mut chosen = field("Renew car insurance");
        chosen.select_all();
        self.add((x, 52.0), (Some(370.0), None), As::Focus, Box::new(chosen));
        let quick = TextBox::new(BoxStyle::QuickAdd, "Quick add", "").hint("Add a new task…");
        self.add(
            (x, 94.0),
            (Some(370.0), Some(30.0)),
            As::Rest,
            Box::new(quick),
        );
        let long =
            "A note long enough to wrap onto several lines, so the box has to scroll. ".repeat(3);
        let notes = TextBox::new(BoxStyle::Field, "Notes", long).area();
        self.add((x, 130.0), (Some(370.0), None), As::Rest, Box::new(notes));
    }

    fn scrolling(&mut self) {
        let x = 610.0;
        let mut row = Stack::horizontal().with_spacing(8.0);
        for name in [
            "All",
            "Personal",
            "Office Work",
            "Project Alpha",
            "Shopping",
            "Home",
        ] {
            row.push(Box::new(
                Button::new(ButtonStyle::ChoiceChip, NONE).label(name),
            ));
        }
        self.add(
            (x, 244.0),
            (Some(370.0), Some(30.0)),
            As::Rest,
            Box::new(ScrollRow::new(Box::new(row))),
        );
        let mut column = Stack::vertical();
        for i in 1..=12 {
            column.push(Box::new(
                Button::new(ButtonStyle::ListMenuItem, NONE).label(format!("Scroll row {i}")),
            ));
        }
        self.add(
            (x, 282.0),
            (Some(180.0), Some(130.0)),
            As::Rest,
            Box::new(ScrollView::new(Box::new(column))),
        );
        let list = VirtualList::new(Rows((0..500).collect()), 32.0);
        self.add(
            (x + 190.0, 282.0),
            (Some(180.0), Some(130.0)),
            As::Rest,
            Box::new(list),
        );
    }

    fn pop_ups(&mut self) {
        let entry = |label: &str| Some(MenuEntry::new(NONE, label));
        let menu = MenuList::new([
            entry("Edit"),
            Some(MenuEntry::new(NONE, "Start focus").enabled_if(false)),
            None,
            entry("Delete"),
        ]);
        self.card((340.0, 580.0), Surface::MENU, As::Down, Box::new(menu));
        let tip = TipText::new("Delete task");
        self.card((540.0, 590.0), Surface::TIP, As::Rest, Box::new(tip));
        let names = ti_win::locale::calendar_names();
        let today = Date::new(2026, 12, 23);
        let calendar = Calendar::new(names, today, Some(Date::new(2026, 12, 30)), NONE);
        self.card((660.0, 430.0), Surface::CARD, As::Rest, Box::new(calendar));
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>) {
        let theme = self.theme;
        canvas.fill_rect(Rect::from_xywh(0.0, 0.0, SIZE.0, SIZE.1), theme.surface);
        for (at, text) in &self.labels {
            let style = TextStyle::body(12.0, theme.text_tertiary).with_vertical_center(true);
            canvas.draw_text(text, *at, &style);
        }
        for cell in &mut self.cells {
            if let Some((at, radius, fill)) = cell.card {
                canvas.fill_rounded_rect(at, radius, fill);
                canvas.draw_rounded_rect(at, radius, theme.stroke, 1.0);
            }
            cell.host.paint(canvas, &theme);
        }
        for (i, fraction) in [0.0, 0.3, 0.75, 1.0].into_iter().enumerate() {
            let centre = (150.0 + 40.0 * i as f32, 600.0);
            draw_ring(
                canvas,
                centre,
                28.0,
                3.0,
                fraction,
                theme.surface_pressed,
                theme.accent,
            );
        }
    }

    fn cell_at(&self, x: f32, y: f32) -> Option<usize> {
        self.cells
            .iter()
            .position(|c| c.host.root().bounds().contains(x, y))
    }

    fn send(&mut self, ctx: &WindowContext, cell: usize, event: Event) {
        if self.cells[cell]
            .host
            .handle_event(event, Some(ctx), &self.theme)
        {
            ctx.invalidate();
        }
    }
}

impl WindowHandler for Gallery {
    fn paint(&mut self, canvas: &mut Canvas<'_>) {
        self.draw(canvas);
    }

    fn mouse_move(&mut self, ctx: &WindowContext, x: f32, y: f32) {
        let over = self.cell_at(x, y);
        for i in 0..self.cells.len() {
            let event = if over == Some(i) {
                Event::MouseMove { x, y }
            } else {
                Event::MouseLeave
            };
            self.send(ctx, i, event);
        }
    }

    fn mouse_down(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        if let Some(i) = self.cell_at(x, y) {
            self.active = i;
            let modifiers = Modifiers::current();
            self.send(
                ctx,
                i,
                Event::MouseDown {
                    button,
                    x,
                    y,
                    modifiers,
                },
            );
        }
    }

    fn mouse_up(&mut self, ctx: &WindowContext, button: MouseButton, x: f32, y: f32) {
        let modifiers = Modifiers::current();
        let active = self.active;
        self.send(
            ctx,
            active,
            Event::MouseUp {
                button,
                x,
                y,
                modifiers,
            },
        );
    }

    fn mouse_wheel(&mut self, ctx: &WindowContext, delta: i32, x: f32, y: f32) {
        if let Some(i) = self.cell_at(x, y) {
            self.send(ctx, i, Event::MouseWheel { delta, x, y });
        }
    }

    fn key_down(&mut self, ctx: &WindowContext, vk: u32) {
        if vk == 0x1B {
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            return;
        }
        let modifiers = Modifiers::current();
        let active = self.active;
        self.send(ctx, active, Event::KeyDown { vk, modifiers });
    }

    fn char_input(&mut self, ctx: &WindowContext, ch: char) {
        let active = self.active;
        self.send(ctx, active, Event::Char(ch));
    }
}

pub fn run(options: &Options) -> Result<i32> {
    let theme = if options
        .theme
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("light"))
    {
        Theme::light()
    } else {
        Theme::dark()
    };
    let mut gallery = Gallery::build(theme);
    if let Some(path) = &options.snap {
        const DPI: u32 = 120;
        let px = |v: f32| (v * DPI as f32 / 96.0).ceil() as u32;
        let (width, height) = (px(SIZE.0), px(SIZE.1));
        let mut surface = OffscreenSurface::new(width, height)?;
        surface.paint(DPI, |c| gallery.draw(c))?;
        snap::save(path.as_ref(), width, height, surface.pixels().to_vec())?;
        return Ok(0);
    }
    let mut at = WindowOptions::new("TaskIsland gallery", 40, 40, SIZE.0, SIZE.1);
    (at.style, at.ex_style) = (WS_POPUP, WS_EX_TOOLWINDOW);
    let window = LayeredWindow::new(at, gallery)?;
    window.show();
    let mut msg = MSG::default();
    // SAFETY: the usual message loop of this thread.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(0)
}
