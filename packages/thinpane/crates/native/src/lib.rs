//! What apps and packages for them have in Rust: functions that JavaScript can call, and
//! components that it can show.

mod app;
pub mod clipboard;
mod component;
mod context;
mod deserialize;
mod emitter;
mod input;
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

pub use app::{Window, app_folder, app_id, app_name, window};
pub use bytes::Bytes;
pub use component::{Component, Nested, View};
pub use context::{Context, Image, ImageSource, Redraw};
pub use emitter::Emitter;
pub use input::{
    Input, Key, KeyUse, Modifiers, Mouse, MouseAction, MouseButton, MouseCursor, Scroll, ShownText,
    TextCursor, Wheel,
};
pub use module::{Error, Module};
pub use rendered::with_rendered;

/// Lines of text, whose letters a component places itself.
pub mod text {
    pub use thinpane_text::{
        Bar, Character, Cluster, Glyphs, Line, Metrics, Picture, Span, SpanPosition, Style,
    };
}

/// What only Thinpane needs, to run apps. It can change in any version, and so can the methods
/// that the docs leave out.
#[doc(hidden)]
pub mod internal {
    pub use crate::{
        app::{set_app, set_window},
        component::Element,
        context::Host,
        emitter::Event,
        module::Function,
        rendered::{Rendered, set_rendered},
        value::Value,
    };

    pub mod clipboard {
        pub use crate::clipboard::server::{Answer, Request, serve};
    }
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

/// All of them together.
impl FromIterator<Native> for Native {
    fn from_iter<I: IntoIterator<Item = Native>>(parts: I) -> Self {
        let mut all = Self::default();
        for Self {
            modules,
            components,
        } in parts
        {
            all.modules.extend(modules);
            all.components.extend(components);
        }
        all
    }
}
