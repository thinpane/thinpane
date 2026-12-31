//! What apps and packages for them have in Rust: functions that JavaScript can call, and
//! components that it can show.

mod app;
pub mod clipboard;
mod component;
mod context;
mod deserialize;
mod emitter;
mod module;
mod rendered;
mod serialize;
mod value;

// What components draw with has to be of the same version.
pub use anyrender;
pub use kurbo;
pub use peniko;
// What the handles of a window are made of too.
pub use raw_window_handle;

pub use app::{Window, app_id, set_app_id, set_window, window};
pub use bytes::Bytes;
pub use component::{Component, Element, Nested, View};
pub use context::{Context, Host, Image, ImageSource};
pub use emitter::{Emitter, Event};
pub use module::{Error, Function, Module};
pub use rendered::{Rendered, set_rendered, with_rendered};
pub use value::Value;

/// Lines of text, whose letters a component places itself.
pub mod text {
    pub use thinpane_text::{Bar, Cluster, Line, Metrics, Picture, Style};
}

/// All that an app has in Rust, or a package adds to it. It's in JavaScript under its names.
///
/// ```
/// use thinpane_native::{Module, Native};
///
/// fn native() -> Native {
///     Native {
///         modules: vec![Module::new("Clock")],
///         ..Native::default()
///     }
/// }
/// ```
#[derive(Default)]
pub struct Native {
    pub modules: Vec<Module>,
    pub components: Vec<Component>,
}
