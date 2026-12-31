//! Files and folders as a whole: what's known about them, and making, moving and deleting them.

use std::{
    fs::{self, File, Metadata},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use thinpane_native::Error;

use crate::location::{in_folder, to_path, to_uri};

/// Says which file it was, which the system's errors don't.
pub fn explain(action: &str, path: &Path, error: &io::Error) -> Error {
    format!("failed to {action} {}: {error}", path.display()).into()
}

/// What JavaScript has: an address, and whether it's a `Directory` or a `File`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    uri: String,
    is_directory: bool,
}

impl Entry {
    fn path(&self) -> Result<PathBuf, Error> {
        to_path(&self.uri)
    }

    /// None if there's nothing, or something else.
    fn metadata(&self) -> Result<Option<Metadata>, Error> {
        let metadata = fs::metadata(self.path()?).ok();
        Ok(metadata.filter(|metadata| metadata.is_dir() == self.is_directory))
    }

    /// The path, if it's really there.
    fn existing(&self) -> Result<PathBuf, Error> {
        let path = self.path()?;
        if self.metadata()?.is_some() {
            return Ok(path);
        }
        let kind = if self.is_directory { "folder" } else { "file" };
        Err(format!("there's no {kind} {}", path.display()).into())
    }
}

pub fn exists(entry: Entry) -> Result<bool, Error> {
    Ok(entry.metadata()?.is_some())
}

/// None if there's nothing.
pub fn is_directory(uri: String) -> Result<Option<bool>, Error> {
    let metadata = fs::metadata(to_path(&uri)?).ok();
    Ok(metadata.map(|metadata| metadata.is_dir()))
}

/// Times are in milliseconds.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    exists: bool,
    uri: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modification_time: Option<f64>,
    /// Not all file systems know it.
    #[serde(skip_serializing_if = "Option::is_none")]
    creation_time: Option<f64>,
    /// The names of what's in a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    files: Option<Vec<String>>,
}

pub fn info(entry: Entry) -> Result<Info, Error> {
    let Some(metadata) = entry.metadata()? else {
        return Ok(Info {
            uri: entry.uri,
            ..Info::default()
        });
    };
    let path = entry.path()?;
    let failed = |error: io::Error| explain("read", &path, &error);
    let (size, files) = if entry.is_directory {
        let names = fs::read_dir(&path)
            .and_then(|entries| {
                entries
                    .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
                    .collect()
            })
            .map_err(failed)?;
        (folder_size(&path), Some(names))
    } else {
        (metadata.len(), None)
    };
    Ok(Info {
        exists: true,
        uri: entry.uri,
        size: Some(size),
        modification_time: metadata.modified().ok().map(milliseconds),
        creation_time: metadata.created().ok().map(milliseconds),
        files,
    })
}

fn milliseconds(time: SystemTime) -> f64 {
    let milliseconds = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs_f64() * 1000.0,
        Err(before) => before.duration().as_secs_f64() * -1000.0,
    };
    milliseconds.floor()
}

/// Of all files in it, other than those that can't be read. Doesn't follow links, which could
/// lead in circles.
fn folder_size(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
        .map(|(path, metadata)| {
            if metadata.is_dir() {
                folder_size(&path)
            } else {
                metadata.len()
            }
        })
        .sum()
}

/// What its name says it is. Empty if there's no file, or nobody knows.
pub fn mime_type(uri: String) -> Result<String, Error> {
    let path = to_path(&uri)?;
    if !path.is_file() {
        return Ok(String::new());
    }
    let kind = mime_guess::from_path(&path).first_raw();
    Ok(kind.unwrap_or_default().to_owned())
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct CreateOptions {
    /// Makes the folders around it too.
    intermediates: bool,
    /// Replaces what's there.
    overwrite: bool,
    /// Keeps a folder that's there.
    idempotent: bool,
}

pub fn create_file(uri: String, options: Option<CreateOptions>) -> Result<(), Error> {
    let options = options.unwrap_or_default();
    let path = to_path(&uri)?;
    let create = || {
        if options.intermediates
            && let Some(folder) = path.parent()
        {
            fs::create_dir_all(folder)?;
        }
        if options.overwrite {
            File::create(&path)
        } else {
            File::create_new(&path)
        }
    };
    create().map_err(|error| explain("create", &path, &error))?;
    Ok(())
}

pub fn create_directory(uri: String, options: Option<CreateOptions>) -> Result<(), Error> {
    let options = options.unwrap_or_default();
    let path = to_path(&uri)?;
    let create = || {
        if path.is_dir() {
            if options.idempotent {
                return Ok(());
            }
            if options.overwrite {
                fs::remove_dir_all(&path)?;
            }
        }
        if options.intermediates
            && let Some(folder) = path.parent()
        {
            fs::create_dir_all(folder)?;
        }
        fs::create_dir(&path)
    };
    create().map_err(|error| explain("create", &path, &error))
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    uri: String,
    is_directory: bool,
}

/// What's in a folder, in no order.
pub fn list(uri: String) -> Result<Vec<Listed>, Error> {
    let folder = to_path(&uri)?;
    let failed = |error: io::Error| explain("read", &folder, &error);
    fs::read_dir(&folder)
        .map_err(failed)?
        .map(|entry| {
            let path = entry.map_err(failed)?.path();
            let is_directory = path.is_dir();
            Ok(Listed {
                uri: to_uri(&path, is_directory)?,
                is_directory,
            })
        })
        .collect()
}

pub fn delete(entry: Entry) -> Result<(), Error> {
    let path = entry.path()?;
    let result = if entry.is_directory {
        fs::remove_dir_all(&path)
    } else {
        fs::remove_file(&path)
    };
    result.map_err(|error| explain("delete", &path, &error))
}

/// Returns the new address, like those that follow.
pub fn rename(entry: Entry, name: String) -> Result<String, Error> {
    let path = entry.existing()?;
    let folder = path.parent().ok_or("the root has no name")?;
    let new = in_folder(folder, &name)?;
    // Where the case of names doesn't matter, it finds itself when only that changes.
    let is_itself = path
        .file_name()
        .is_some_and(|old| old.to_string_lossy().to_lowercase() == name.to_lowercase())
        && is_same(&path, &new);
    if new.symlink_metadata().is_ok() && !is_itself {
        return Err(already_there(&new));
    }
    fs::rename(&path, &new).map_err(|error| explain("rename", &path, &error))?;
    to_uri(&new, entry.is_directory)
}

fn already_there(path: &Path) -> Error {
    format!("{} is already there", path.display()).into()
}

fn is_same(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

pub fn copy(entry: Entry, to: Entry, overwrite: bool) -> Result<String, Error> {
    let from = entry.existing()?;
    let new = make_room(&from, &entry, &to, overwrite)?;
    copy_all(&from, &new).map_err(|error| explain("copy", &from, &error))?;
    to_uri(&new, entry.is_directory)
}

pub fn move_to(entry: Entry, to: Entry, overwrite: bool) -> Result<String, Error> {
    let from = entry.existing()?;
    let new = make_room(&from, &entry, &to, overwrite)?;
    let result = match fs::rename(&from, &new) {
        // Only a copy can get to another disk.
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => copy_all(&from, &new)
            .and_then(|()| {
                if entry.is_directory {
                    fs::remove_dir_all(&from)
                } else {
                    fs::remove_file(&from)
                }
            }),
        result => result,
    };
    result.map_err(|error| explain("move", &from, &error))?;
    to_uri(&new, entry.is_directory)
}

/// Where something goes: into a folder that's there, or else to the exact place. Deletes what's
/// there if it may.
fn make_room(from: &Path, entry: &Entry, to: &Entry, overwrite: bool) -> Result<PathBuf, Error> {
    let mut new = to.path()?;
    if to.is_directory {
        if !entry.is_directory || new.is_dir() {
            new.push(from.file_name().ok_or("the root has no name")?);
        }
    } else if entry.is_directory {
        return Err("a folder can't become a file".into());
    }

    // Its folder has to be there already, which finds links that lead back.
    let folder = new.parent().unwrap_or(&new);
    let folder = folder
        .canonicalize()
        .map_err(|error| explain("open", folder, &error))?;
    let real = from
        .canonicalize()
        .map_err(|error| explain("open", from, &error))?;
    if entry.is_directory && folder.starts_with(&real) {
        return Err(format!("{} can't go into itself", from.display()).into());
    }

    if let Ok(metadata) = new.symlink_metadata() {
        if !overwrite {
            return Err(already_there(&new));
        }
        // It would delete what it's about to copy.
        if new.canonicalize().is_ok_and(|new| real.starts_with(new)) {
            return Err(format!("{} can't replace itself", from.display()).into());
        }
        let deleted = if metadata.is_dir() {
            fs::remove_dir_all(&new)
        } else {
            fs::remove_file(&new)
        };
        deleted.map_err(|error| explain("delete", &new, &error))?;
    }
    Ok(new)
}

/// Links in a folder stay links.
fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_symlink() {
            copy_link(&from, &to)?;
        } else {
            copy_all(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

#[cfg(windows)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};

    let target = fs::read_link(from)?;
    if from.is_dir() {
        symlink_dir(target, to)
    } else {
        symlink_file(target, to)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::symlink;

    use tempfile::{TempDir, tempdir};

    use super::*;

    /// A folder with a file `a`, and a folder `b` with a file `c` and a link to it.
    fn example() -> TempDir {
        let folder = tempdir().unwrap();
        fs::write(folder.path().join("a"), "one").unwrap();
        fs::create_dir(folder.path().join("b")).unwrap();
        fs::write(folder.path().join("b/c"), "three").unwrap();
        symlink("c", folder.path().join("b/link")).unwrap();
        folder
    }

    fn uri(folder: &TempDir, name: &str) -> String {
        folder.path().join(name).to_str().unwrap().to_owned()
    }

    fn file(folder: &TempDir, name: &str) -> Entry {
        Entry {
            uri: uri(folder, name),
            is_directory: false,
        }
    }

    fn directory(folder: &TempDir, name: &str) -> Entry {
        Entry {
            is_directory: true,
            ..file(folder, name)
        }
    }

    fn read(folder: &TempDir, name: &str) -> Option<String> {
        fs::read_to_string(folder.path().join(name)).ok()
    }

    #[test]
    fn tells_files_from_folders() {
        let folder = example();
        assert!(exists(file(&folder, "a")).unwrap());
        assert!(!exists(directory(&folder, "a")).unwrap());
        assert!(exists(directory(&folder, "b")).unwrap());
        assert!(!exists(file(&folder, "b")).unwrap());
        assert_eq!(is_directory(uri(&folder, "b")).unwrap(), Some(true));
        assert_eq!(is_directory(uri(&folder, "x")).unwrap(), None);

        let known = info(file(&folder, "a")).unwrap();
        assert_eq!((known.exists, known.size), (true, Some(3)));
        assert!(known.modification_time.unwrap() > 1.7e12);
        let known = info(directory(&folder, "")).unwrap();
        // The link has the length of its text.
        assert_eq!(known.size, Some(3 + 5 + 1));
        let mut names = known.files.unwrap();
        names.sort();
        assert_eq!(names, ["a", "b"]);
        assert!(!info(file(&folder, "x")).unwrap().exists);
    }

    #[test]
    fn knows_types() {
        let folder = tempdir().unwrap();
        for (name, kind) in [("a.PNG", "image/png"), ("b", ""), ("c.md", "text/markdown")] {
            fs::write(folder.path().join(name), "").unwrap();
            assert_eq!(mime_type(uri(&folder, name)).unwrap(), kind);
        }
        assert_eq!(mime_type(uri(&folder, "missing.png")).unwrap(), "");
    }

    #[test]
    fn creates() {
        let folder = example();
        let options = |intermediates, overwrite, idempotent| {
            Some(CreateOptions {
                intermediates,
                overwrite,
                idempotent,
            })
        };
        assert!(create_file(uri(&folder, "a"), None).is_err());
        assert_eq!(read(&folder, "a").as_deref(), Some("one"));
        create_file(uri(&folder, "a"), options(false, true, false)).unwrap();
        assert_eq!(read(&folder, "a").as_deref(), Some(""));
        assert!(create_file(uri(&folder, "d/e"), None).is_err());
        create_file(uri(&folder, "d/e"), options(true, false, false)).unwrap();

        assert!(create_directory(uri(&folder, "b"), None).is_err());
        assert!(create_directory(uri(&folder, "b"), options(true, false, false)).is_err());
        create_directory(uri(&folder, "b"), options(false, false, true)).unwrap();
        assert!(read(&folder, "b/c").is_some());
        create_directory(uri(&folder, "b"), options(false, true, false)).unwrap();
        assert!(read(&folder, "b/c").is_none());
        assert!(create_directory(uri(&folder, "f/g"), None).is_err());
        create_directory(uri(&folder, "f/g"), options(true, false, false)).unwrap();
    }

    #[test]
    fn copies() {
        let folder = example();
        // Into a folder, and to a place.
        copy(file(&folder, "a"), directory(&folder, "b"), false).unwrap();
        assert_eq!(read(&folder, "b/a").as_deref(), Some("one"));
        assert!(copy(file(&folder, "a"), file(&folder, "b/c"), false).is_err());
        assert_eq!(read(&folder, "b/c").as_deref(), Some("three"));
        copy(file(&folder, "a"), file(&folder, "b/c"), true).unwrap();
        assert_eq!(read(&folder, "b/c").as_deref(), Some("one"));

        let new = copy(directory(&folder, "b"), directory(&folder, "d"), false).unwrap();
        assert!(new.ends_with("/d/"), "{new}");
        assert_eq!(read(&folder, "d/c").as_deref(), Some("one"));
        let link = fs::read_link(folder.path().join("d/link")).unwrap();
        assert_eq!(link, Path::new("c"));
        copy(directory(&folder, "b"), directory(&folder, "d"), false).unwrap();
        assert_eq!(read(&folder, "d/b/c").as_deref(), Some("one"));
    }

    #[test]
    fn never_loses_what_it_copies() {
        let folder = example();
        symlink("b", folder.path().join("back")).unwrap();
        for overwrite in [false, true] {
            assert!(copy(file(&folder, "a"), file(&folder, "a"), overwrite).is_err());
            assert!(copy(file(&folder, "b/c"), file(&folder, "back/c"), overwrite).is_err());
            assert!(copy(directory(&folder, "b"), directory(&folder, "b"), overwrite).is_err());
            assert!(
                copy(
                    directory(&folder, "b"),
                    directory(&folder, "b/x"),
                    overwrite
                )
                .is_err()
            );
            assert!(
                copy(
                    directory(&folder, "b"),
                    directory(&folder, "back"),
                    overwrite
                )
                .is_err()
            );
            assert!(copy(directory(&folder, "b"), file(&folder, "a"), overwrite).is_err());
            assert!(move_to(file(&folder, "x"), file(&folder, "a"), overwrite).is_err());
        }
        assert_eq!(read(&folder, "a").as_deref(), Some("one"));
        assert_eq!(read(&folder, "b/c").as_deref(), Some("three"));
    }

    #[test]
    fn moves_and_renames() {
        let folder = example();
        let new = move_to(file(&folder, "a"), directory(&folder, "b"), false).unwrap();
        assert!(new.ends_with("/b/a"), "{new}");
        assert_eq!(read(&folder, "a"), None);
        assert!(rename(file(&folder, "b/a"), "c".to_owned()).is_err());
        assert!(rename(file(&folder, "b/a"), "../a".to_owned()).is_err());
        assert!(rename(file(&folder, "b/link"), "c".to_owned()).is_err());
        assert_eq!(read(&folder, "b/c").as_deref(), Some("three"));
        rename(file(&folder, "b/a"), "d".to_owned()).unwrap();
        assert_eq!(read(&folder, "b/d").as_deref(), Some("one"));
        rename(directory(&folder, "b"), "e".to_owned()).unwrap();
        assert_eq!(read(&folder, "e/c").as_deref(), Some("three"));
    }

    #[test]
    fn moves_to_other_disks() {
        // It's in memory, unlike the other.
        let Ok(other) = tempfile::tempdir_in("/dev/shm") else {
            return;
        };
        let folder = tempfile::tempdir_in("/var/tmp").unwrap();
        fs::create_dir(folder.path().join("b")).unwrap();
        fs::write(folder.path().join("b/c"), "three").unwrap();
        move_to(directory(&folder, "b"), directory(&other, "b"), false).unwrap();
        assert_eq!(read(&other, "b/c").as_deref(), Some("three"));
        assert!(!folder.path().join("b").exists());
    }

    #[test]
    fn deletes_and_lists() {
        let folder = example();
        assert!(delete(file(&folder, "b")).is_err());
        assert!(delete(directory(&folder, "a")).is_err());
        let mut listed = list(uri(&folder, "b")).unwrap();
        listed.sort_by(|one, other| one.uri.cmp(&other.uri));
        assert_eq!(listed.len(), 2);
        assert!(listed[0].uri.ends_with("/b/c") && !listed[0].is_directory);

        symlink(folder.path().join("b"), folder.path().join("back")).unwrap();
        delete(directory(&folder, "back")).unwrap();
        assert!(read(&folder, "b/c").is_some());
        delete(directory(&folder, "b")).unwrap();
        delete(file(&folder, "a")).unwrap();
        assert_eq!(list(uri(&folder, "")).unwrap(), []);
        assert!(list(uri(&folder, "b")).is_err());
    }
}
