//! Files from other apps, for JavaScript.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use thinpane_runtime::{Blobs, Directory, FileBlob};
use url::Url;

/// The type of folders on Linux, which has no official one.
pub const DIRECTORY: &str = "inode/directory";

/// Where the files are that another app gave the addresses of. Others are left out.
pub fn paths(addresses: &[String]) -> impl Iterator<Item = PathBuf> {
    addresses
        .iter()
        .filter_map(|address| Url::parse(address).ok())
        .filter(|url| url.scheme() == "file")
        .filter_map(|url| url.to_file_path().ok())
}

/// The MIME type that its name stands for, or nothing.
pub fn kind(path: &Path) -> &'static str {
    mime_guess::from_path(path).first_raw().unwrap_or_default()
}

/// Its data stays on the disk.
pub fn add(path: PathBuf, blobs: &Blobs) -> Option<FileBlob> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let kind = kind(&path).to_owned();
    let uri = Url::from_file_path(&path).ok()?.into();
    let modified = fs::metadata(&path).and_then(|metadata| metadata.modified());
    let shown = path.to_string_lossy().into_owned();
    let (blob_id, size) = blobs.add_file(path);
    Some(FileBlob {
        blob_id,
        size: size as f64,
        kind,
        name,
        last_modified: modified.map_or(0.0, to_js),
        uri,
        path: shown,
    })
}

/// Takes the folders out, which can't be read like files.
pub fn without_directories(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<Directory>) {
    let (directories, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| path.is_dir());
    let directories = directories.iter().filter_map(|path| directory(path));
    (files, directories.collect())
}

fn directory(path: &Path) -> Option<Directory> {
    let name = path.file_name().unwrap_or(path.as_os_str());
    Some(Directory {
        name: name.to_string_lossy().into_owned(),
        uri: Url::from_directory_path(path).ok()?.into(),
        // Without the slash at the end that addresses have.
        path: path.components().as_path().to_string_lossy().into_owned(),
    })
}

/// In whole milliseconds, like JavaScript counts time.
pub fn to_js(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0.0, |time| time.as_millis() as f64)
}
