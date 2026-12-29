//! What modules can know of the app they're in.

use std::sync::OnceLock;

static ID: OnceLock<String> = OnceLock::new();

/// The one in its `App`, like `org.example.app`.
///
/// # Panics
///
/// If no app runs, like in tests of a module.
pub fn app_id() -> &'static str {
    ID.get().expect("no app runs")
}

/// Only for who runs the app, before it makes modules.
pub fn set_app_id(id: &str) {
    ID.get_or_init(|| id.to_owned());
}
