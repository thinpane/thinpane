//! What `@thinpane/notifications` does in Rust. JavaScript checks what's in notifications, and
//! calls one function after the other.

#[cfg(target_os = "linux")]
#[path = "system/linux.rs"]
mod system;
#[cfg(not(target_os = "linux"))]
#[path = "system/others.rs"]
mod system;

use serde::Deserialize;
use thinpane_native::{Module, Native};

pub fn native() -> Native {
    let module = Module::new("ThinpaneNotifications")
        .function("isSupported", || Ok(system::IS_SUPPORTED))
        .task("show", |notification: Notification| {
            system::show(notification)
        })
        .task("dismiss", |identifier: String| system::dismiss(&identifier))
        .task("dismissAll", system::dismiss_all)
        .task("presented", || Ok(system::presented()));
    Native {
        modules: vec![module],
        ..Native::default()
    }
}

#[derive(Deserialize)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "only Linux shows them so far")
)]
struct Notification {
    /// The app's own, or one that JavaScript made up. Another one with it replaces this.
    identifier: String,
    title: String,
    body: String,
    /// The address of a file.
    image: Option<String>,
    /// Without it, the desktop decides.
    sound: Option<bool>,
    urgency: Urgency,
    /// All that JavaScript knows of it, as it may have reloaded when it needs that again.
    json: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Urgency {
    Low,
    Normal,
    Critical,
}
