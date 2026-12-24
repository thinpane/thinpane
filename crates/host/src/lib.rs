//! Shows a React Native app in a window.

mod appearance;
mod boxes;
mod delegate;
mod development;
mod downloads;
mod filter;
mod gradient;
mod image;
mod image_loader;
mod input;
mod links;
mod tree;
mod window;
mod workers;

use std::{
    error::Error,
    fs,
    path::{self, Path},
};

use url::Url;

/// An app from a bundle made by Metro.
pub struct App<'a> {
    /// A domain that belongs to its author, backwards, and its name, like
    /// `org.example.app`. It says whose files are whose, so it can't change.
    pub id: &'a str,
    /// The window's.
    pub title: &'a str,
    /// The name the bundle registers with `AppRegistry`.
    pub component: &'a str,
    pub bundle: &'a Path,
}

/// Opens a window with an app, and runs until it's closed. In development mode, Metro
/// makes the bundle each time instead.
pub fn run(app: &App) -> Result<(), Box<dyn Error>> {
    if !is_valid_id(app.id) {
        return Err(format!("`{}` isn't an identifier like `org.example.app`", app.id).into());
    }
    if cfg!(debug_assertions)
        && let Some(url) = development::url()
    {
        window::run(app, &url, None)?;
        return Ok(());
    }
    let bundle = app.bundle;
    let script = fs::read(bundle)
        .map_err(|error| format!("failed to read the bundle {}: {error}", bundle.display()))?;
    let url = Url::from_file_path(path::absolute(bundle)?).expect("absolute paths have URLs");
    window::run(app, &url, Some(script))?;
    Ok(())
}

/// It has to work as the name of a folder.
fn is_valid_id(id: &str) -> bool {
    let is_valid = |part: &str| {
        let mut characters = part.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
            && characters.all(|other| other.is_ascii_alphanumeric() || "-_".contains(other))
    };
    id.contains('.') && id.split('.').all(is_valid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_identifiers() {
        for id in ["org.example.app", "com.a-b.c_d", "a.1"] {
            assert!(is_valid_id(id), "{id}");
        }
        for id in [
            "", "app", "org..app", "../a.b", "a.b/c", ".a.b", "a.b.", "a.-b",
        ] {
            assert!(!is_valid_id(id), "{id}");
        }
    }
}
