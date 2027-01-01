//! What's pasted into a `TextInput` that also takes files.

use std::time::SystemTime;

use thinpane_native::{
    Error,
    clipboard::{self, Format},
};
use thinpane_runtime::{Blobs, FileBlob, Paste};

use crate::files;

/// Waits for the app that copied, so the thread with the windows can't call it. `accepted` are the
/// MIME types of the files that the `TextInput` takes.
pub fn read(accepted: &[String], blobs: &Blobs) -> Paste {
    find(accepted, blobs).unwrap_or_else(|error| {
        eprintln!("warning: failed to paste: {error}");
        Paste::default()
    })
}

fn find(accepted: &[String], blobs: &Blobs) -> Result<Paste, Error> {
    let formats = clipboard::formats()?;
    // File managers copy the paths as text too.
    if formats.contains(&Format::Files) {
        let addresses = clipboard::read(Format::Files)?.files;
        let (paths, mut directories) =
            files::without_directories(files::paths(&addresses).collect());
        let files: Vec<_> = paths
            .into_iter()
            .filter(|path| accepts(accepted, files::kind(path)))
            .filter_map(|path| files::add(path, blobs))
            .collect();
        if !accepts(accepted, files::DIRECTORY) {
            directories.clear();
        }
        if !files.is_empty() || !directories.is_empty() {
            return Ok(Paste {
                files,
                directories,
                ..Paste::default()
            });
        }
    }
    // Some apps, like spreadsheets, copy a picture of the text too.
    if formats.contains(&Format::Text)
        && let Some(text) = clipboard::read(Format::Text)?.text
        && !text.is_empty()
    {
        return Ok(Paste {
            text,
            ..Paste::default()
        });
    }
    let mut paste = Paste::default();
    if formats.contains(&Format::Image)
        && let Some(image) = clipboard::read(Format::Image)?.image
        && let Some((kind, extension)) = thinpane_images::kind(&image)
        && accepts(accepted, kind)
    {
        paste.files.push(FileBlob {
            size: image.len() as f64,
            blob_id: blobs.add(image.into()),
            kind: kind.to_owned(),
            // Browsers call it that too.
            name: format!("image.{extension}"),
            last_modified: files::to_js(SystemTime::now()),
            uri: String::new(),
            path: String::new(),
        });
    }
    Ok(paste)
}

/// Whether a type is one of those that are accepted, which can be like `image/*`.
fn accepts(accepted: &[String], kind: &str) -> bool {
    accepted.iter().any(|accepted| {
        let accepted = accepted.trim().to_ascii_lowercase();
        match accepted.strip_suffix('*') {
            Some("*/") => true,
            Some(start) => start.ends_with('/') && kind.starts_with(start),
            None => !kind.is_empty() && accepted == kind,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_types() {
        for (accepted, kind, expected) in [
            ("image/png", "image/png", true),
            (" Image/PNG", "image/png", true),
            ("image/png", "image/jpeg", false),
            ("image/*", "image/jpeg", true),
            ("image/*", "video/mp4", false),
            ("*/*", "video/mp4", true),
            // Nobody knows what it is.
            ("*/*", "", true),
            ("image/*", "", false),
            ("inode/directory", files::DIRECTORY, true),
            ("*/*", files::DIRECTORY, true),
            ("image/*", files::DIRECTORY, false),
            ("", "", false),
            ("*", "image/png", false),
        ] {
            let accepted = [accepted.to_owned()];
            assert_eq!(accepts(&accepted, kind), expected, "{accepted:?} {kind}");
        }
        assert!(!accepts(&[], "image/png"));
    }
}
