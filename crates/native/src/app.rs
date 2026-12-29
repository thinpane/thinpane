//! What modules can know of the app they're in.

use std::{
    any::Any,
    sync::{Arc, Mutex, OnceLock, Weak},
};

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle,
};

static ID: OnceLock<String> = OnceLock::new();
static WINDOW: Mutex<Option<KnownWindow>> = Mutex::new(None);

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

struct KnownWindow {
    window: RawWindowHandle,
    display: RawDisplayHandle,
    /// Doesn't keep it open.
    alive: Weak<dyn Any + Send + Sync>,
}

// SAFETY: the handles are only pointers and numbers. Who uses them has to know what the system
// allows on other threads.
unsafe impl Send for KnownWindow {}

/// One of the app's, for what the system shows on top of it, like a dialog. It stays open for as
/// long as this is kept.
pub struct Window {
    window: RawWindowHandle,
    display: RawDisplayHandle,
    _alive: Arc<dyn Any + Send + Sync>,
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the window is still open.
        Ok(unsafe { WindowHandle::borrow_raw(self.window) })
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: the window is still open, and needs it.
        Ok(unsafe { DisplayHandle::borrow_raw(self.display) })
    }
}

/// The window that the user used last, if it's still open.
pub fn window() -> Option<Window> {
    let known = WINDOW.lock().unwrap();
    let known = known.as_ref()?;
    Some(Window {
        window: known.window,
        display: known.display,
        _alive: known.alive.upgrade()?,
    })
}

/// Only for who runs the app, on the thread with its windows.
pub fn set_window<W>(window: &Arc<W>)
where
    W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
{
    let (Ok(handle), Ok(display)) = (window.window_handle(), window.display_handle()) else {
        return;
    };
    let alive: Arc<dyn Any + Send + Sync> = window.clone();
    *WINDOW.lock().unwrap() = Some(KnownWindow {
        window: handle.as_raw(),
        display: display.as_raw(),
        alive: Arc::downgrade(&alive),
    });
}
