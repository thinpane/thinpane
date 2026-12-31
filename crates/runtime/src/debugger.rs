//! Lets React Native DevTools debug the app.

use std::sync::Arc;

use cxx::SharedPtr;
use thinpane_network::Client;
use url::Url;

use crate::{ffi, sockets::Sockets};

/// What the user does in DevTools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebuggerEvent {
    /// JavaScript stopped at a breakpoint, or goes on.
    Paused(bool),
    /// The app should start again.
    Reload,
}

/// Is told of them, on the debugger's own thread.
pub struct DebuggerEvents(Box<dyn Fn(DebuggerEvent) + Send>);

impl DebuggerEvents {
    pub fn paused(&self, is_paused: bool) {
        (self.0)(DebuggerEvent::Paused(is_paused));
    }

    pub fn reload_requested(&self) {
        (self.0)(DebuggerEvent::Reload);
    }
}

/// The app's side of React Native DevTools, which stay open while runtimes come and go.
/// There can be one runtime at a time. Only debug builds have what it needs.
pub struct Debugger(pub(crate) SharedPtr<ffi::Debugger>);

impl Debugger {
    /// The URL is of React Native's inspector proxy, which runs next to Metro.
    pub fn new(
        url: &Url,
        app_id: &str,
        app_name: &str,
        on_event: impl Fn(DebuggerEvent) + Send + 'static,
    ) -> Self {
        let events = Box::new(DebuggerEvents(Box::new(on_event)));
        let sockets = Box::new(Sockets::new(Arc::new(Client::default())));
        Self(ffi::new_debugger(
            events,
            sockets,
            url.as_str(),
            app_id,
            app_name,
        ))
    }

    /// Goes on after a breakpoint.
    pub fn resume(&self) {
        self.0.resume();
    }
}
