//! Tells assistive tools, like screen readers, what's in the window. While there are none,
//! nothing is done.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Live, Node, NodeId, Role,
    TreeId, TreeInfo, TreeUpdate,
};
use accesskit_xplat::Adapter;
use kurbo::Rect;
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::WindowEvent,
    event_loop::EventLoopProxy,
    raw_window_handle::HasWindowHandle,
    window::Window,
};

use crate::{
    delegate::Wake,
    menu::Menu,
    tree::{ROOT, ViewTree},
};

pub struct Accessibility {
    adapter: Adapter,
    told: Arc<Told>,
    /// What the app wanted to be said last. It's told as a text in the window, which isn't
    /// on screen.
    announcement: Option<(NodeId, Node)>,
}

/// The first node for what the app wants to be said. Those for views are far below, see
/// `text_runs`.
const ANNOUNCEMENTS: NodeId = NodeId(1 << 63);

/// What assistive tools know. It's empty when they have to be told everything.
type Told = Mutex<HashMap<NodeId, Node>>;

impl Accessibility {
    /// The window must not have been shown yet. Its root view has the tag `root`.
    pub fn new(window: &Window, root: i32, proxy: EventLoopProxy<Wake>) -> Self {
        let told = Arc::<Told>::default();
        let start = Start {
            told: Arc::clone(&told),
            root,
            proxy: proxy.clone(),
        };
        let act = Act {
            root,
            proxy: proxy.clone(),
        };
        let stop = Stop {
            told: Arc::clone(&told),
            root,
            proxy,
        };
        let handle = window.window_handle().expect("the window is open");
        Self {
            adapter: Adapter::with_split_handlers(handle.as_raw(), start, act, stop),
            told,
            announcement: None,
        }
    }

    /// Has to be called with all events, before anything else is done with them.
    pub fn handle(&mut self, window: &Window, event: &WindowEvent) {
        match event {
            WindowEvent::Focused(is_focused) => self.adapter.set_focus(*is_focused),
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                // Wayland doesn't tell where windows are.
                let outer = window.outer_position().unwrap_or_default();
                let inner = window.inner_position().unwrap_or_default();
                self.adapter.set_window_bounds(
                    bounds(outer, window.outer_size()),
                    bounds(inner, window.inner_size()),
                );
            }
            _ => {}
        }
    }

    /// Whether there are assistive tools.
    pub fn is_used(&self) -> bool {
        !self.told.lock().unwrap().is_empty()
    }

    /// Has screen readers say something with the next update. Returns false without any.
    pub fn announce(&mut self, text: &str, is_urgent: bool) -> bool {
        let is_used = self.is_used();
        if is_used {
            // Only one that's new is said, even if it's the same as the last.
            let last = self.announcement.as_ref().map(|(id, _)| *id);
            let id = last.map_or(ANNOUNCEMENTS, |id| NodeId(id.0 + 1));
            let mut node = Node::new(Role::Label);
            node.set_value(text);
            node.set_live(if is_urgent {
                Live::Assertive
            } else {
                Live::Polite
            });
            self.announcement = Some((id, node));
        }
        is_used
    }

    /// Has to be called when the views may have changed. `area` is the window's, from
    /// where the app starts in it and in logical pixels. `order` is for [`ViewTree::order`].
    pub fn update(
        &mut self,
        tree: &mut ViewTree,
        order: impl FnOnce() -> Vec<i32>,
        menu: Option<&Menu>,
        title: &str,
        area: Rect,
        scale: f64,
    ) {
        self.adapter.update_if_active(|| {
            let mut told = self.told.lock().unwrap();
            let is_first = told.is_empty();
            tree.order(order);
            let mut nodes = tree.describe(title, area, scale);
            if is_first {
                self.announcement = None;
            }
            let window = nodes.iter_mut().find(|(id, _)| *id == ROOT);
            let (_, window) = window.expect("the window is always described");
            let mut others = Vec::new();
            if let Some(menu) = menu {
                others = menu.describe();
                window.push_child(menu.id());
            }
            if let Some((id, announcement)) = &self.announcement {
                window.push_child(*id);
                others.push((*id, announcement.clone()));
            }
            nodes.extend(others);
            let mut known = HashMap::with_capacity(nodes.len());
            let mut changed = Vec::new();
            for (id, node) in nodes {
                if told.get(&id) != Some(&node) {
                    changed.push((id, node.clone()));
                }
                known.insert(id, node);
            }
            *told = known;
            TreeUpdate {
                nodes: changed,
                tree: is_first.then(|| TreeInfo::new(ROOT)),
                tree_id: TreeId::ROOT,
                focus: menu
                    .map(Menu::described_focus)
                    .or_else(|| tree.described_focus())
                    .unwrap_or(ROOT),
            }
        });
    }
}

fn bounds(position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> accesskit::Rect {
    accesskit::Rect::from_origin_size(
        (f64::from(position.x), f64::from(position.y)),
        (f64::from(size.width), f64::from(size.height)),
    )
}

/// These run on other threads.
struct Start {
    told: Arc<Told>,
    root: i32,
    proxy: EventLoopProxy<Wake>,
}

impl ActivationHandler for Start {
    /// The views are on the main thread, which is asked to describe them.
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.told.lock().unwrap().clear();
        let _ = self.proxy.send_event(Wake::Accessibility(self.root));
        None
    }
}

struct Stop {
    told: Arc<Told>,
    root: i32,
    proxy: EventLoopProxy<Wake>,
}

impl DeactivationHandler for Stop {
    fn deactivate_accessibility(&mut self) {
        *self.told.lock().unwrap() = HashMap::new();
        let _ = self.proxy.send_event(Wake::Accessibility(self.root));
    }
}

struct Act {
    root: i32,
    proxy: EventLoopProxy<Wake>,
}

impl ActionHandler for Act {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.proxy.send_event(Wake::Assist(self.root, request));
    }
}
