//! What's pasted into a `TextInput` that also takes files.

use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use native::{
    Error,
    clipboard::{self, Format},
};
use runtime::{Blobs, Paste, PastedFile};
use url::Url;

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
        let files: Vec<_> = clipboard::read(Format::Files)?
            .files
            .iter()
            .filter_map(|address| Url::parse(address).ok())
            .filter(|url| url.scheme() == "file")
            .filter_map(|url| url.to_file_path().ok())
            .filter_map(|path| add_file(&path, accepted, blobs))
            .collect();
        if !files.is_empty() {
            return Ok(Paste {
                text: String::new(),
                files,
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
            files: Vec::new(),
        });
    }
    let mut paste = Paste::default();
    if formats.contains(&Format::Image)
        && let Some(image) = clipboard::read(Format::Image)?.image
        && let Some((kind, extension)) = images::kind(&image)
        && accepts(accepted, kind)
    {
        paste.files.push(PastedFile {
            size: image.len() as f64,
            blob_id: blobs.add(image.into()),
            kind: kind.to_owned(),
            // Browsers call it that too.
            name: format!("image.{extension}"),
            last_modified: to_js(SystemTime::now()),
        });
    }
    Ok(paste)
}

fn add_file(path: &Path, accepted: &[String], blobs: &Blobs) -> Option<PastedFile> {
    let kind = mime_guess::from_path(path).first_raw().unwrap_or_default();
    if !accepts(accepted, kind) {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().into_owned();
    let modified = fs::metadata(path).and_then(|metadata| metadata.modified());
    let (blob_id, size) = blobs.add_file(path.to_owned());
    Some(PastedFile {
        blob_id,
        size: size as f64,
        kind: kind.to_owned(),
        name,
        last_modified: modified.map_or(0.0, to_js),
    })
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

/// In whole milliseconds, like JavaScript counts time.
fn to_js(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0.0, |time| time.as_millis() as f64)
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
            ("", "", false),
            ("*", "image/png", false),
        ] {
            let accepted = [accepted.to_owned()];
            assert_eq!(accepts(&accepted, kind), expected, "{accepted:?} {kind}");
        }
        assert!(!accepts(&[], "image/png"));
    }
}
