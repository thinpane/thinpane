//! The system's dialogs that pick files and folders.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(target_os = "linux"))]
mod others;

use std::path::PathBuf;

use serde::Deserialize;
use thinpane_native::Error;

use crate::location::{to_path, to_uri};

#[cfg(target_os = "linux")]
use linux::show;
#[cfg(not(target_os = "linux"))]
use others::show;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    /// Where it starts.
    initial_uri: Option<String>,
    /// Like `image/png` or `image/*`. Any file if it's empty.
    mime_types: Vec<String>,
    /// Whether to pick more than one.
    is_multiple: bool,
    /// Whether to pick folders instead of files.
    is_directory: bool,
}

impl Options {
    /// The folder where it starts. For a file, that's the one it's in.
    fn folder(&self) -> Result<Option<PathBuf>, Error> {
        let Some(uri) = &self.initial_uri else {
            return Ok(None);
        };
        let mut path = to_path(uri)?;
        if path.is_file() {
            path.pop();
        }
        Ok(Some(path))
    }

    /// The types that files can have, if that matters.
    fn types(&self) -> &[String] {
        let is_any = self.is_directory || self.mime_types.iter().any(|kind| kind == "*/*");
        if is_any { &[] } else { &self.mime_types }
    }
}

/// Waits for the user. Returns the addresses, or None if they cancelled it.
pub fn pick(options: Options) -> Result<Option<Vec<String>>, Error> {
    let Some(paths) = show(&options)? else {
        return Ok(None);
    };
    let uris = paths.iter().map(|path| to_uri(path, options.is_directory));
    uris.collect::<Result<_, _>>().map(Some)
}
