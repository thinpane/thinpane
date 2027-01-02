//! Shows a React Native app in a window.

mod accessibility;
mod appearance;
mod blink;
mod boxes;
mod clipboard;
mod colors;
mod delegate;
mod details;
mod development;
mod direction;
mod downloads;
mod event_loop;
mod files;
mod filter;
mod fingers;
mod frames;
mod gradient;
mod image;
mod image_loader;
mod input;
mod input_method;
mod keys;
mod links;
mod menu;
mod paste;
mod paused;
mod problem;
mod scrollbars;
#[cfg(target_os = "linux")]
mod settings;
mod shortcuts;
mod swipe;
mod system;
mod text_input;
mod text_size;
mod text_styles;
mod tree;
mod uncaught;
mod visibility;
mod window;
mod window_buttons;
mod words;
mod workers;

use std::{error::Error, fs::File, io, path::Path};

use bytes::Bytes;
use memmap2::Mmap;
use thinpane_native::Native;
use thinpane_text::FontFile;
use url::Url;

use details::Details;

pub use thinpane_native as native;

/// An app from a bundle made by Metro. It needs its `details` and a
/// `component`, and `..App::default()` can fill in the rest.
pub struct App<'a> {
    /// What's in its `app.json`, as `include_str!("../app.json")`. It has the app's `id` and
    /// its `name`.
    ///
    /// The `id` is a domain that belongs to its author, backwards, and the app's name, like
    /// `org.example.app`. It says whose files are whose, so it can't change. The `name` is the
    /// one for people, and the window's title.
    pub details: &'a str,
    /// The window's size when it opens, in logical pixels and without the title bar.
    /// Some systems choose it themselves.
    pub width: u32,
    pub height: u32,
    /// How small the user can make it.
    pub min_width: u32,
    pub min_height: u32,
    /// The window's.
    pub title_bar: TitleBar,
    /// What its windows show until the app has drawn something, and wherever it draws nothing.
    pub background: Background,
    /// The name the bundle registers with `AppRegistry`.
    pub component: &'a str,
    /// By default, it's `index.bundle`. Like the fonts, it's in the folder of the app's files,
    /// see [`native::app_folder`], unless the path is absolute.
    pub bundle: Option<&'a Path>,
    /// Files of fonts that come with the app, in TrueType or OpenType. `fontFamily`
    /// takes the name of a font's family, or of its file without the extension.
    pub fonts: &'a [&'a Path],
    /// What makes the native modules and components it has of its own, and those of
    /// packages. They're made again whenever it reloads.
    pub native: &'a [fn() -> Native],
}

impl Default for App<'_> {
    fn default() -> Self {
        Self {
            details: "",
            width: 800,
            height: 600,
            min_width: 0,
            min_height: 0,
            title_bar: TitleBar::default(),
            background: Background::default(),
            component: "",
            bundle: None,
            fonts: &[],
            native: &[],
        }
    }
}

/// Who draws a window's title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TitleBar {
    /// The system does. Where it doesn't, like on GNOME, there's a small one with the title
    /// and the usual buttons. One of the app's own can look better.
    #[default]
    System,
    /// The app does, with a `WindowDragArea`. On macOS, the system's buttons are still there,
    /// on top of it.
    Custom,
}

/// The colors behind an app, like `0xffffff` for white. They should be the app's own, so that
/// nothing flashes when it starts. White by default, as text is black.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Background {
    pub light: u32,
    /// In dark mode.
    pub dark: u32,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            light: 0xffffff,
            dark: 0xffffff,
        }
    }
}

/// Only the parts of the file that are used take memory, and the system can drop them again,
/// as it can read them from the file. So it must not change while the app runs, like the
/// program itself. Replacing it is fine, as the old one stays until it isn't used any more.
fn map(path: &Path) -> io::Result<Bytes> {
    // SAFETY: what's installed isn't changed in place, as the above says.
    let map = unsafe { Mmap::map(&File::open(path)?) }?;
    Ok(Bytes::from_owner(map))
}

/// Opens a window with an app, and runs until it's closed. In development mode, Metro
/// makes the bundle each time instead.
pub fn run(app: &App) -> Result<(), Box<dyn Error>> {
    let details = Details::parse(app.details)?;
    thinpane_native::internal::set_app(&details.id, &details.name);
    let folder = native::app_folder()?;
    let load = |path: &&Path| {
        let path = folder.join(path);
        FontFile::load(&path)
            .map_err(|error| format!("failed to load the font {}: {error}", path.display()))
    };
    let fonts = app.fonts.iter().map(load).collect::<Result<Vec<_>, _>>()?;
    if cfg!(debug_assertions)
        && let Some(url) = development::url()
    {
        event_loop::run(app, &details, &fonts, &url, None)?;
        return Ok(());
    }
    let bundle = folder.join(app.bundle.unwrap_or(Path::new("index.bundle")));
    let script = map(&bundle)
        .map_err(|error| format!("failed to read the bundle {}: {error}", bundle.display()))?;
    let url = Url::from_file_path(&bundle).expect("absolute paths have URLs");
    event_loop::run(app, &details, &fonts, &url, Some(script))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_which_font_is_missing() {
        let app = App {
            details: r#"{"id": "org.example.app", "name": "App"}"#,
            fonts: &[Path::new("fonts/Missing.ttf")],
            ..App::default()
        };
        let error = run(&app).unwrap_err().to_string();
        let font = native::app_folder().unwrap().join("fonts/Missing.ttf");
        let start = format!("failed to load the font {}: ", font.display());
        assert!(error.starts_with(&start), "{error}");
    }
}
