//! The dialogs of Windows and macOS.

use std::path::PathBuf;

use rfd::FileDialog;
use thinpane_native::Error;

use super::Options;

pub fn show(options: &Options) -> Result<Option<Vec<PathBuf>>, Error> {
    let mut dialog = FileDialog::new();
    if let Some(window) = thinpane_native::window() {
        dialog = dialog.set_parent(&window);
    }
    if let Some(folder) = options.folder()? {
        dialog = dialog.set_directory(folder);
    }
    let types = options.types();
    // These systems know files by their extensions.
    let extensions: Vec<_> = types
        .iter()
        .flat_map(|kind| mime_guess::get_mime_extensions_str(kind).unwrap_or_default())
        .collect();
    if !extensions.is_empty() {
        dialog = dialog.add_filter(types.join(", "), &extensions);
    }
    Ok(match (options.is_directory, options.is_multiple) {
        (false, false) => dialog.pick_file().map(|file| vec![file]),
        (false, true) => dialog.pick_files(),
        (true, false) => dialog.pick_folder().map(|folder| vec![folder]),
        (true, true) => dialog.pick_folders(),
    })
}
