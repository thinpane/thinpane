//! Where databases are.

use std::path::{Component, Path, PathBuf};

use thinpane_native::Error;
use url::Url;

/// What SQLite calls a database that's gone once it's closed.
pub const IN_MEMORY: &str = ":memory:";

/// The app's own, which may not be there yet.
pub fn default_directory() -> Result<String, Error> {
    let shared = dirs::data_dir().ok_or("the system has no folder for the data of apps")?;
    to_text(shared.join(thinpane_native::app_id()).join("SQLite"))
}

/// The path of a database in a folder, which is either a path or a `file://` address.
pub fn resolve(name: String, directory: Option<String>) -> Result<String, Error> {
    if name == IN_MEMORY {
        return Ok(name);
    }
    let directory = match directory {
        Some(directory) => directory,
        None => default_directory()?,
    };
    let folder = to_path(&directory)?;
    let mut path = folder.clone();
    for component in Path::new(&name).components() {
        match component {
            // It's in the folder even if it starts with a slash, like in Expo's.
            Component::RootDir | Component::CurDir => {}
            Component::Normal(part) => path.push(part),
            Component::ParentDir | Component::Prefix(_) => {
                return Err(format!("`{name}` isn't in the folder with the databases").into());
            }
        }
    }
    if path == folder {
        return Err("a database needs a name".into());
    }
    to_text(path)
}

fn to_path(text: &str) -> Result<PathBuf, Error> {
    let path = if text.starts_with("file:") {
        Url::parse(text)?
            .to_file_path()
            .map_err(|()| format!("{text} isn't the address of a folder on this computer"))?
    } else {
        PathBuf::from(text)
    };
    if !path.is_absolute() {
        return Err(format!("`{text}` is neither a `file://` address nor an absolute path").into());
    }
    // The same folder always has the same path, without a slash at the end.
    Ok(path.components().collect())
}

fn to_text(path: PathBuf) -> Result<String, Error> {
    path.into_os_string()
        .into_string()
        .map_err(|path| format!("{} isn't text", path.display()).into())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn resolved(name: &str, directory: &str) -> Option<String> {
        resolve(name.to_owned(), Some(directory.to_owned())).ok()
    }

    #[test]
    fn finds_databases() {
        for (name, directory, path) in [
            ("a.db", "/b", "/b/a.db"),
            ("/a.db", "/b//", "/b/a.db"),
            ("./c/a b.db", "file:///b%20c/", "/b c/c/a b.db"),
            (":memory:", "/b", ":memory:"),
        ] {
            assert_eq!(resolved(name, directory).as_deref(), Some(path));
        }
    }

    #[test]
    fn refuses_what_is_no_database() {
        for (name, directory) in [
            ("", "/b"),
            ("/", "/b"),
            ("../a.db", "/b"),
            ("a.db", ""),
            ("a.db", "b"),
            ("a.db", "file://example.org/b"),
        ] {
            assert_eq!(resolved(name, directory), None, "{name} in {directory}");
        }
    }
}
