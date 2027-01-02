//! What modules can know of the app they're in.

use std::{
    any::Any,
    env, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
};

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle,
};

static DETAILS: OnceLock<Details> = OnceLock::new();
static WINDOW: Mutex<Option<KnownWindow>> = Mutex::new(None);

/// What's in the app's `app.json`.
struct Details {
    id: String,
    name: String,
}

/// The one in its `app.json`, like `org.example.app`.
///
/// # Panics
///
/// If no app runs, like in tests of a module.
pub fn app_id() -> &'static str {
    &details().id
}

/// What users call it, from its `app.json`.
///
/// # Panics
///
/// If no app runs, like in tests of a module.
pub fn app_name() -> &'static str {
    &details().name
}

fn details() -> &'static Details {
    DETAILS.get().expect("no app runs")
}

/// To be called before the app makes modules.
pub fn set_app(id: &str, name: &str) {
    DETAILS.get_or_init(|| Details {
        id: id.to_owned(),
        name: name.to_owned(),
    });
}

/// The folder with the files that come with the app. It's the program's own, or `Resources` in
/// apps for macOS.
pub fn app_folder() -> io::Result<PathBuf> {
    Ok(files_of(&env::current_exe()?))
}

fn files_of(program: &Path) -> PathBuf {
    let folder = program.parent().unwrap_or(Path::new("/"));
    match folder.parent() {
        // Only programs can be next to the program there, or it can't be signed.
        Some(contents) if folder.ends_with("Contents/MacOS") => contents.join("Resources"),
        _ => folder.to_owned(),
    }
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

/// To be called on the thread with the windows.
///
/// The window is open for as long as `alive` is.
pub fn set_window(
    window: &(impl HasWindowHandle + HasDisplayHandle),
    alive: Arc<dyn Any + Send + Sync>,
) {
    let (Ok(handle), Ok(display)) = (window.window_handle(), window.display_handle()) else {
        return;
    };
    *WINDOW.lock().unwrap() = Some(KnownWindow {
        window: handle.as_raw(),
        display: display.as_raw(),
        alive: Arc::downgrade(&alive),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_files_of_apps() {
        let files = |program| files_of(Path::new(program));
        assert_eq!(files("/opt/app/app"), Path::new("/opt/app"));
        assert_eq!(
            files("/Applications/App.app/Contents/MacOS/app"),
            Path::new("/Applications/App.app/Contents/Resources")
        );
    }
}
