//! Shows a React Native app in a window.

mod boxes;
mod delegate;
mod downloads;
mod filter;
mod gradient;
mod image;
mod image_loader;
mod input;
mod tree;
mod window;
mod workers;

use std::{
    error::Error,
    fs,
    path::{self, Path},
};

use url::Url;

/// Opens a window with an app from a bundle made by Metro, and runs until it's
/// closed. `app` is the name the bundle registers with `AppRegistry`.
pub fn run(title: &str, app: &str, bundle: &Path) -> Result<(), Box<dyn Error>> {
    let script = fs::read(bundle)
        .map_err(|error| format!("failed to read the bundle {}: {error}", bundle.display()))?;
    let url = Url::from_file_path(path::absolute(bundle)?).expect("absolute paths have URLs");
    window::run(title, app, &script, url.as_str())?;
    Ok(())
}
