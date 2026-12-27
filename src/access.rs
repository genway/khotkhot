//! Describes the window to screen readers and other assistive technology.

use crate::App;
use crate::ui::{Id, Item, Kind, TOP, View};
use accesskit::{Action, ActionData, ActionHandler, ActionRequest, Live, Node, NodeId, Rect, Role, Toggled, Tree, TreeUpdate};
#[cfg(windows)]
use accesskit::ActivationHandler;
#[cfg(windows)]
pub use accesskit_windows::{Adapter, QueuedEvents};
#[cfg(unix)]
#[cfg_attr(target_os = "linux", path = "access/linux.rs")]
#[cfg_attr(target_os = "macos", path = "access/mac.rs")]
mod reader;
#[cfg(unix)]
pub use reader::{Adapter, QueuedEvents};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Carries an action to the window's own thread.
pub const ACTION: u32 = WM_APP + 1;
pub const PRESS: isize = -1;
pub const FOCUS: isize = -2;
pub const RAISE: isize = -3;
pub const LOWER: isize = -4;

const ROOT: NodeId = NodeId(0);
const NOTICE: NodeId = NodeId(1);

pub struct Handler(usize);

impl Handler {
    pub fn new(window: HWND) -> Handler {
        Handler(window.0 as usize)
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        let action = match (request.action, request.data) {
            (Action::Click, _) => PRESS,
            (Action::Focus, _) => FOCUS,
            (Action::Increment, _) => RAISE,
            (Action::Decrement, _) => LOWER,
            // Anything else is a new value for the slider.
            (Action::SetValue, Some(ActionData::NumericValue(value))) => value.clamp(0.0, 1000.0) as isize,
            _ => return,
        };
        let _ = unsafe { PostMessageW(HWND(self.0 as _), ACTION, WPARAM(request.target.0 as usize), LPARAM(action)) };
    }
}

/// Hands over a tree that was made before the request.
#[cfg(windows)]
pub struct Ready(pub Option<TreeUpdate>);

#[cfg(windows)]
impl ActivationHandler for Ready {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

/// `scale` turns layout units into pixels.
pub fn tree(app: &App, scale: f64) -> TreeUpdate {
    let items = app.items();
    let mut root = Node::new(Role::Window);
    root.set_label("KhotKhot");
    root.set_children(items.iter().map(|item| NodeId(item.id.code())).chain([NOTICE]).collect::<Vec<_>>());
    // Always there, so that screen readers notice when its text changes.
    let mut notice = Node::new(Role::Label);
    notice.set_value(app.notice.as_deref().unwrap_or_default());
    notice.set_live(Live::Polite);
    let mut nodes = vec![(ROOT, root), (NOTICE, notice)];
    nodes.extend(items.iter().map(|item| (NodeId(item.id.code()), node(app, item, TOP, scale))));
    let focus = app.focus.filter(|id| items.iter().any(|item| item.id == *id));
    TreeUpdate { nodes, tree: Some(Tree::new(ROOT)), focus: focus.map_or(ROOT, |id| NodeId(id.code())) }
}

/// `top` is how far the items' origin is below the window's edge.
pub fn node(app: &App, item: &Item, top: f32, scale: f64) -> Node {
    let mut node = Node::new(match item.kind {
        Kind::Button if matches!(item.id, Id::Link(_)) => Role::Link,
        Kind::Button => Role::Button,
        Kind::Switch(_) => Role::Switch,
        Kind::Radio(_) => Role::RadioButton,
        Kind::Slider(..) => Role::Slider,
        Kind::List => Role::ComboBox,
        Kind::Row(_) => Role::ListBoxOption,
        Kind::Tab(_) => Role::Tab,
    });
    node.set_label(item.label.as_str());
    let edge = |value: f32| value as f64 * scale;
    let area = item.area.inset(0.0, top, 0.0, -top);
    node.set_bounds(Rect { x0: edge(area.x), y0: edge(area.y), x1: edge(area.x + area.w), y1: edge(area.y + area.h) });
    if !matches!(item.id, Id::Key(_)) {
        node.add_action(Action::Focus);
    }
    if !matches!(item.kind, Kind::Slider(..)) {
        node.add_action(Action::Click);
    }
    match item.kind {
        Kind::Switch(on) | Kind::Radio(on) => node.set_toggled(if on { Toggled::True } else { Toggled::False }),
        Kind::Row(chosen) | Kind::Tab(chosen) => node.set_selected(chosen),
        Kind::List => {
            node.set_value(app.voices[app.voice].name.as_str());
            node.set_expanded(app.view == View::Sounds);
        }
        Kind::Slider(value, least, most) => {
            node.set_numeric_value(value as f64);
            node.set_min_numeric_value(least as f64);
            node.set_max_numeric_value(most as f64);
            node.set_numeric_value_step(5.0);
            for action in [Action::Increment, Action::Decrement, Action::SetValue] {
                node.add_action(action);
            }
        }
        Kind::Button => {}
    }
    node
}
