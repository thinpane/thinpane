//! Lets the portal put a dialog on top of a window.

use thinpane_native::{
    Window,
    raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle},
};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols::xdg::foreign::zv2::client::{
    zxdg_exported_v2::{self, ZxdgExportedV2},
    zxdg_exporter_v2::ZxdgExporterV2,
};

/// A window that other programs can find, until this is dropped.
pub struct Parent {
    name: String,
    exported: ZxdgExportedV2,
    connection: Connection,
}

/// What the compositor calls the window.
#[derive(Default)]
struct Handle(Option<String>);

impl Parent {
    /// None if the desktop can't do it. The dialog then is a window like others.
    pub fn of(window: &Window) -> Option<Self> {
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

        let (globals, mut queue): (_, EventQueue<Handle>) =
            registry_queue_init(&connection).ok()?;
        let events = queue.handle();
        let exporter: ZxdgExporterV2 = globals.bind(&events, 1..=1, ()).ok()?;
        let exported = exporter.export_toplevel(&surface, &events, ());
        exporter.destroy();
        let mut handle = Handle::default();
        let answer = queue.roundtrip(&mut handle);
        let parent = Self {
            name: format!("wayland:{}", handle.0.as_deref().unwrap_or_default()),
            exported,
            connection,
        };
        (answer.is_ok() && handle.0.is_some()).then_some(parent)
    }

    /// As the portal wants it.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for Parent {
    fn drop(&mut self) {
        self.exported.destroy();
        // The window may not send anything itself for long.
        let _ = self.connection.flush();
    }
}

impl Dispatch<ZxdgExportedV2, ()> for Handle {
    fn event(
        handle: &mut Self,
        _: &ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle: name } = event {
            handle.0 = Some(name);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Handle {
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

delegate_noop!(Handle: ZxdgExporterV2);
