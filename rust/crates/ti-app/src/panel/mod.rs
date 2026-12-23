//! The open panel: a widget tree built once and brought up to date from each `panel` message. It talks to nobody:
//! what the user does comes out as [`Act`]s.

pub mod acts;
mod root;
mod switcher;
mod widgets;

use std::time::Instant;

use ti_bridge::{Command, Panel};
use ti_ui::graphics::{Canvas, Transform2D};
use ti_ui::theme::Theme;
use ti_ui::widget::{Constraints, Event, Widget, WidgetHost};
use ti_ui::window::{CursorKind, WindowContext};

pub use acts::Act;
pub use root::{MAX_HEIGHT, WIDTH};

use acts::{Actions, Part, entry};
use root::Root;

use crate::island::expressions::Reaction;
use crate::island::face::FaceRig;

/// The header face is the island's face at this size.
const FACE_SCALE: f32 = 28.0 / crate::island::face::FRAME.1;

pub struct PanelView {
    host: WidgetHost,
    actions: Actions,
    chip_ids: switcher::Ids,
    data: Panel,
    pub face: FaceRig,
    /// The setting "Lists at the top": a drop-down instead of chips.
    drop_down: bool,
}

fn more_menu() -> Act {
    Act::Menu(vec![
        entry("This week…", Act::send(&Command::OpenWeek)),
        entry("Clear completed…", Act::send(&Command::ClearCompleted)),
        entry("Settings…", Act::Settings),
        entry("Exit TaskIsland", Act::Exit),
    ])
}

impl PanelView {
    pub fn new() -> Self {
        let mut actions = Actions::default();
        let root = Root::new(&mut actions, more_menu());
        let mut face = FaceRig::new();
        face.show(Reaction::Neutral, false, None, false, Instant::now());
        Self {
            host: WidgetHost::new(Box::new(root)),
            actions,
            chip_ids: switcher::Ids::new(),
            data: Panel::default(),
            face,
            drop_down: false,
        }
    }

    fn root(&mut self) -> &mut Root {
        self.host
            .root_mut()
            .as_any_mut()
            .downcast_mut()
            .expect("the panel's root")
    }

    pub fn set_look(&mut self, mascot: bool, drop_down: bool, theme: &Theme) {
        self.root().mascot = mascot;
        if self.drop_down != drop_down {
            self.drop_down = drop_down;
            self.build_switcher(theme);
        }
    }

    fn build_switcher(&mut self, theme: &Theme) {
        let Self {
            data,
            actions,
            chip_ids,
            drop_down,
            ..
        } = self;
        let switcher = if *drop_down {
            switcher::drop_down(&data.chips, actions, chip_ids)
        } else {
            switcher::chips(&data.chips, theme.accent, actions, chip_ids)
        };
        self.root().switcher = switcher;
    }

    /// Brings the widgets up to date with a new message.
    pub fn update(&mut self, panel: Panel, theme: &Theme) {
        let chips_changed = self.data.chips.len() != panel.chips.len()
            || self
                .data
                .chips
                .iter()
                .zip(&panel.chips)
                .any(|(a, b)| !same_chip(a, b));
        self.data = panel;
        let outstanding = self.data.header.outstanding;
        let searching = self.data.search.on;
        let root = self.root();
        root.outstanding = outstanding;
        root.searching = searching;
        if chips_changed {
            self.build_switcher(theme);
        }
    }

    /// Lays the panel out and says how high it is.
    pub fn layout(&mut self, limit: f32) -> f32 {
        let size = self.host.measure(Constraints {
            min_width: WIDTH,
            max_width: WIDTH,
            max_height: limit,
            ..Constraints::UNBOUNDED
        });
        self.host.layout(ti_ui::graphics::Rect::from_xywh(
            0.0,
            0.0,
            WIDTH,
            size.height,
        ));
        size.height
    }

    /// Paints at the panel's own origin.
    pub fn paint(&mut self, canvas: &mut Canvas<'_>, theme: &Theme) {
        self.host.paint(canvas, theme);
        let root = self.root();
        if root.mascot {
            let slot = root.face_slot();
            // The rig's own pill starts at (4, 4).
            let place = Transform2D::scale(FACE_SCALE, FACE_SCALE).then(Transform2D::translate(
                slot.left - 4.0 * FACE_SCALE,
                slot.top - 4.0 * FACE_SCALE,
            ));
            canvas.with_transform(place, widgets::face_shell);
            self.face.draw(canvas, place, 1.0);
        }
    }

    /// One input event, in the panel's own coordinates. Returns whether to repaint and what was asked for.
    pub fn event(
        &mut self,
        event: Event,
        window: Option<&WindowContext>,
        theme: &Theme,
    ) -> (bool, Vec<Act>) {
        let repaint = self.host.handle_event(event, window, theme);
        let acts = self
            .host
            .take_clicked()
            .into_iter()
            .filter_map(|c| self.actions.get(c.0).cloned())
            .collect();
        (repaint, acts)
    }

    pub fn cursor_at(&self, x: f32, y: f32) -> CursorKind {
        self.host.cursor_at(x, y)
    }

    /// The tooltip that is due now.
    pub fn tooltip(&self) -> Option<&str> {
        self.host
            .tooltip_visible()
            .then(|| self.host.tooltip_text())
            .flatten()
    }

    /// The menu under the list button and where the button is.
    pub fn list_menu(&mut self) -> (Box<dyn Widget>, ti_ui::graphics::Rect) {
        self.actions.forget(Part::Popup);
        let menu = switcher::list_menu(&self.data.chips, &mut self.actions);
        let bounds = self.root().switcher.bounds();
        // The button is the switcher without the "+" beside it.
        let button =
            ti_ui::graphics::Rect::new(bounds.left, bounds.top, bounds.right - 38.0, bounds.bottom);
        (menu, button)
    }

    /// A context menu's widget; its entries report actions of this panel.
    pub fn menu(&mut self, entries: &[Option<acts::Entry>]) -> ti_ui::popup::MenuList {
        self.actions.forget(Part::Popup);
        let actions = &mut self.actions;
        ti_ui::popup::MenuList::new(entries.iter().map(|e| {
            e.as_ref().map(|e| {
                let id = actions.add(Part::Popup, e.act.clone());
                ti_ui::popup::MenuEntry::new(id, e.label).enabled_if(e.enabled)
            })
        }))
    }

    /// What a choice in a pop-up stands for.
    pub fn act_of(&self, action: ti_ui::widget::ActionId) -> Option<Act> {
        self.actions.get(action).cloned()
    }

    pub fn access(&self, out: &mut Vec<ti_ui::access::AccessNode>) {
        self.host.root().access(out);
    }
}

fn same_chip(a: &ti_bridge::Chip, b: &ti_bridge::Chip) -> bool {
    (a.id, &a.name, &a.color, a.count, a.selected) == (b.id, &b.name, &b.color, b.count, b.selected)
        && (a.can_move_left, a.can_move_right) == (b.can_move_left, b.can_move_right)
}
