//! Screen-reader support (UI Automation, through AccessKit).
//!
//! A window describes what it shows as a flat list of [`AccessNode`]s under one root with the window's name. Nothing is
//! sent while no screen reader has asked, and nothing when the list has not changed. Actions from a screen reader arrive
//! on another thread; they are queued and a message is posted, so widgets are only touched on the UI thread.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub use accesskit::{Action, Role};
use accesskit::{
    ActionData, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Toggled, TreeId,
    TreeInfo, TreeUpdate,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::graphics::Rect;
use crate::widget::WidgetId;

/// Posted to a window when a screen reader has asked for something.
pub const WM_ACCESS_ACTION: u32 = WM_APP + 0x200;

const ROOT: NodeId = NodeId(0);

/// One thing a screen reader can find. `bounds` are in DIPs of the window; [`Tree::update`] turns them into pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessNode {
    pub id: WidgetId,
    pub role: Role,
    pub name: String,
    pub help: String,
    pub value: Option<String>,
    pub toggled: Option<bool>,
    /// The chosen one of a set (a tab of a window, a segment).
    pub selected: Option<bool>,
    /// A slider: its value, its least, its most and one step.
    pub range: Option<[f64; 4]>,
    pub bounds: Rect,
    pub enabled: bool,
    pub focused: bool,
}

impl AccessNode {
    pub fn new(id: WidgetId, role: Role, name: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            role,
            name: name.into(),
            help: String::new(),
            value: None,
            toggled: None,
            selected: None,
            range: None,
            bounds,
            enabled: true,
            focused: false,
        }
    }
}

/// What a window shows: its name and the nodes inside, with the window's pixels per DIP.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub name: String,
    pub nodes: Vec<AccessNode>,
    pub scale: f32,
}

impl Tree {
    pub fn update(&self) -> TreeUpdate {
        let mut root = Node::new(Role::Window);
        root.set_label(self.name.as_str());
        root.set_children(
            self.nodes
                .iter()
                .map(|n| NodeId(n.id.value()))
                .collect::<Vec<_>>(),
        );
        let mut focus = ROOT;
        let mut nodes = vec![(ROOT, root)];
        for n in &self.nodes {
            let mut node = Node::new(n.role);
            node.set_label(n.name.as_str());
            // Plain text is read from its value.
            if n.role == Role::Label {
                node.set_value(n.name.as_str());
            }
            if !n.help.is_empty() {
                node.set_description(n.help.as_str());
            }
            if let Some(value) = &n.value {
                node.set_value(value.as_str());
            }
            if let Some(on) = n.toggled {
                node.set_toggled(Toggled::from(on));
            }
            if let Some(on) = n.selected {
                node.set_selected(on);
            }
            if let Some([value, min, max, step]) = n.range {
                node.set_numeric_value(value);
                node.set_min_numeric_value(min);
                node.set_max_numeric_value(max);
                node.set_numeric_value_step(step);
            }
            let pixel = |v: f32| f64::from(v * self.scale);
            node.set_bounds(accesskit::Rect {
                x0: pixel(n.bounds.left),
                y0: pixel(n.bounds.top),
                x1: pixel(n.bounds.right),
                y1: pixel(n.bounds.bottom),
            });
            if !n.enabled {
                node.set_disabled();
            } else if matches!(n.role, Role::TextInput | Role::Slider) {
                node.add_action(Action::Focus);
                node.add_action(Action::SetValue);
            } else if !matches!(n.role, Role::Label | Role::Group) {
                node.add_action(Action::Focus);
                node.add_action(Action::Click);
                // A drop-down is opened through expand and collapse, as the WPF one is.
                if n.role == Role::ComboBox {
                    node.set_expanded(false);
                    node.add_action(Action::Expand);
                }
            }
            if n.focused {
                focus = NodeId(n.id.value());
            }
            nodes.push((NodeId(n.id.value()), node));
        }
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus,
        }
    }
}

/// An action a screen reader asked for: the node, what, and the new text of `SetValue`.
pub type Asked = (WidgetId, Action, Option<String>);

#[derive(Clone, Default)]
struct Queue(Arc<Mutex<VecDeque<Asked>>>);

struct Actions {
    queue: Queue,
    hwnd: isize,
}

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        let value = match request.data {
            Some(ActionData::Value(text)) => Some(text.to_string()),
            Some(ActionData::NumericValue(n)) => Some(n.to_string()),
            _ => None,
        };
        let asked = (
            WidgetId::from_value(request.target_node.0),
            request.action,
            value,
        );
        if let Ok(mut queue) = self.queue.0.lock() {
            queue.push_back(asked);
        }
        let hwnd = HWND(self.hwnd as *mut core::ffi::c_void);
        // SAFETY: posting never blocks; a destroyed window only makes it fail.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_ACCESS_ACTION, WPARAM(0), LPARAM(0)) };
    }
}

struct Ready(Option<TreeUpdate>);

impl ActivationHandler for Ready {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

/// The adapter of one window. Made while the window is still hidden.
pub(crate) struct Access {
    adapter: accesskit_windows::Adapter,
    queue: Queue,
    sent: Option<Tree>,
    /// A screen reader has asked for the window; until then its tree is not even built.
    pub(crate) listening: bool,
}

/// Events to raise once nothing of the window is borrowed: raising can send the window messages.
pub(crate) type Events = Option<accesskit_windows::QueuedEvents>;

impl Access {
    pub(crate) fn new(hwnd: HWND) -> Self {
        let queue = Queue::default();
        let actions = Actions {
            queue: queue.clone(),
            hwnd: hwnd.0 as isize,
        };
        Self {
            adapter: accesskit_windows::Adapter::new(
                accesskit_windows::HWND(hwnd.0),
                false,
                actions,
            ),
            queue,
            sent: None,
            listening: false,
        }
    }

    pub(crate) fn take_actions(&self) -> Vec<Asked> {
        self.queue
            .0
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }

    /// Sends `tree` when it differs from the last one and a screen reader is listening.
    pub(crate) fn changed(&mut self, tree: Tree) -> Events {
        if self.sent.as_ref() == Some(&tree) {
            return None;
        }
        let update = tree.update();
        self.sent = Some(tree);
        self.adapter.update_if_active(|| update)
    }

    pub(crate) fn focus(&mut self, focused: bool) -> Events {
        self.adapter.update_window_focus_state(focused)
    }

    /// Answers `WM_GETOBJECT`. The answer is turned into a result by the caller, after its borrow ends.
    pub(crate) fn get_object(
        &mut self,
        wparam: WPARAM,
        lparam: LPARAM,
        tree: Option<Tree>,
    ) -> Option<impl Into<accesskit_windows::LRESULT> + use<>> {
        let mut ready = Ready(tree.map(|t| t.update()));
        let answer = self.adapter.handle_wm_getobject(
            accesskit_windows::WPARAM(wparam.0),
            accesskit_windows::LPARAM(lparam.0),
            &mut ready,
        );
        self.listening |= answer.is_some();
        answer
    }
}

pub(crate) fn result(answer: impl Into<accesskit_windows::LRESULT>) -> LRESULT {
    let result: accesskit_windows::LRESULT = answer.into();
    LRESULT(result.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_has_the_window_as_root_and_pixel_bounds() {
        let id = WidgetId::next();
        let mut node = AccessNode::new(id, Role::Button, "Add", Rect::new(1.0, 2.0, 3.0, 4.0));
        node.focused = true;
        let tree = Tree {
            name: "TaskIsland".into(),
            nodes: vec![node],
            scale: 1.25,
        };
        let update = tree.update();
        assert_eq!(update.nodes.len(), 2);
        assert_eq!(update.nodes[0].1.label(), Some("TaskIsland"));
        assert_eq!(update.nodes[0].1.children(), [NodeId(id.value())]);
        assert_eq!(update.focus, NodeId(id.value()));
        let bounds = update.nodes[1].1.bounds().expect("bounds");
        assert_eq!((bounds.x0, bounds.y1), (1.25, 5.0));
    }
}
