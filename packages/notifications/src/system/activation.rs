//! Brings a window to the front, which the desktop only allows after a click.

use thinpane_native::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

struct Events;

/// Does it to the one that the user used last. The token is what the desktop gave for the click.
///
/// Nothing happens if that window is closed, or the desktop can't do it.
pub fn activate_window(token: String) {
    let _ = try_to_activate_window(token);
}

fn try_to_activate_window(token: String) -> Option<()> {
    let window = thinpane_native::window()?;
    let (RawWindowHandle::Wayland(surface), RawDisplayHandle::Wayland(display)) = (
        window.window_handle().ok()?.as_raw(),
        window.display_handle().ok()?.as_raw(),
    ) else {
        return None;
    };
    // SAFETY: the window keeps both for as long as it's open, which it is.
    let (backend, surface) = unsafe {
        (
            Backend::from_foreign_display(display.display.as_ptr().cast()),
            ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()),
        )
    };
    let connection = Connection::from_backend(backend);
    let surface = WlSurface::from_id(&connection, surface.ok()?).ok()?;

    let (globals, queue): (_, EventQueue<Events>) = registry_queue_init(&connection).ok()?;
    let activation: XdgActivationV1 = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
    activation.activate(token, &surface);
    activation.destroy();
    connection.flush().ok()
}

impl Dispatch<WlRegistry, GlobalListContents> for Events {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Events: XdgActivationV1);
