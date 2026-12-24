//! Tells assistive tools, like screen readers, what's in the window. While there are none,
//! nothing is done.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, TreeId,
    TreeInfo, TreeUpdate,
};
use accesskit_winit::Adapter;
use kurbo::Size;
use winit::{
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::Window,
};

use crate::{
    delegate::Wake,
    tree::{ROOT, ViewTree},
};

pub struct Accessibility {
    adapter: Adapter,
    told: Arc<Told>,
}

/// What assistive tools know. It's empty when they have to be told everything.
type Told = Mutex<HashMap<NodeId, Node>>;

impl Accessibility {
    /// The window must not have been shown yet.
    pub fn new(event_loop: &ActiveEventLoop, window: &Window, proxy: EventLoopProxy<Wake>) -> Self {
        let told = Arc::<Told>::default();
        let start = Start {
            told: Arc::clone(&told),
            proxy: proxy.clone(),
        };
        let act = Act(proxy);
        let stop = Stop(Arc::clone(&told));
        Self {
            adapter: Adapter::with_direct_handlers(event_loop, window, start, act, stop),
            told,
        }
    }

    /// Has to be called with all events, before anything else is done with them.
    pub fn handle(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    /// Whether there are assistive tools.
    pub fn is_used(&self) -> bool {
        !self.told.lock().unwrap().is_empty()
    }

    /// Has to be called when the views may have changed. `size` is the window's in logical
    /// pixels.
    pub fn update(&mut self, tree: &ViewTree, title: &str, size: Size, scale: f64) {
        self.adapter.update_if_active(|| {
            let mut told = self.told.lock().unwrap();
            let is_first = told.is_empty();
            let nodes = tree.describe(title, size, scale);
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
                focus: tree.described_focus().unwrap_or(ROOT),
            }
        });
    }
}

/// These run on other threads.
struct Start {
    told: Arc<Told>,
    proxy: EventLoopProxy<Wake>,
}

impl ActivationHandler for Start {
    /// The views are on the main thread, which is asked to describe them.
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.told.lock().unwrap().clear();
        let _ = self.proxy.send_event(Wake::Accessibility);
        None
    }
}

struct Stop(Arc<Told>);

impl DeactivationHandler for Stop {
    fn deactivate_accessibility(&mut self) {
        *self.0.lock().unwrap() = HashMap::new();
    }
}

struct Act(EventLoopProxy<Wake>);

impl ActionHandler for Act {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.0.send_event(Wake::Assist(request));
    }
}
