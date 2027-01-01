//! Turns addresses into paths, and paths into addresses. Going through a path makes sure that
//! a file always has the same address.

use std::path::{Component, Path, PathBuf};

use thinpane_native::Error;
use url::Url;

pub fn is_uri(text: &str) -> bool {
    text.starts_with("file:")
}

/// The path of a `file://` address, or of a path that starts at the root.
pub fn to_path(text: &str) -> Result<PathBuf, Error> {
    if is_uri(text) {
        let path = Url::parse(text)?
            .to_file_path()
            .map_err(|()| format!("{text} isn't the address of a file on this computer"))?;
        // Without the slash that folders end with.
        return Ok(normalize(&path));
    }
    let path = Path::new(text);
    if !path.is_absolute() {
        return Err(format!("`{text}` is neither a `file://` address nor an absolute path").into());
    }
    Ok(normalize(path))
}

/// A path as text. It's only exact if it's valid Unicode, unlike its address.
pub fn path(uri: String) -> Result<String, Error> {
    Ok(to_path(&uri)?.to_string_lossy().into_owned())
}

/// The addresses of folders end with a slash.
pub fn to_uri(path: &Path, is_directory: bool) -> Result<String, Error> {
    let url = if is_directory {
        Url::from_directory_path(path)
    } else {
        Url::from_file_path(path)
    };
    url.map(String::from)
        .map_err(|()| format!("{} has no address", path.display()).into())
}

/// Without what goes nowhere, like `.`, and what leads back, like `..`.
pub fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match normal.components().next_back() {
                Some(Component::Normal(_)) => {
                    normal.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => normal.push(component),
            },
            component => normal.push(component),
        }
    }
    normal
}

/// Adds the parts to a path. They're below it even if they start with a slash.
pub fn append(path: &Path, parts: &[String]) -> Result<PathBuf, Error> {
    let mut path = path.to_owned();
    for part in parts {
        if is_uri(part) {
            return Err(format!("{part} can only be the first part").into());
        }
        for component in Path::new(part).components() {
            match component {
                Component::RootDir => {}
                Component::Prefix(_) => {
                    return Err(format!("`{part}` can only be the first part").into());
                }
                component => path.push(component),
            }
        }
    }
    Ok(normalize(&path))
}

/// The address of the file or folder that the parts lead to.
pub fn resolve(parts: Vec<String>, is_directory: bool) -> Result<String, Error> {
    let (first, rest) = parts.split_first().ok_or("a file needs an address")?;
    to_uri(&append(&to_path(first)?, rest)?, is_directory)
}

/// The path of something in a folder.
pub fn in_folder(folder: &Path, name: &str) -> Result<PathBuf, Error> {
    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(only)), None) if only == name => Ok(folder.join(name)),
        _ => Err(format!("`{name}` isn't a name").into()),
    }
}

/// The address of something in a folder.
pub fn child(folder: String, name: String, is_directory: bool) -> Result<String, Error> {
    to_uri(&in_folder(&to_path(&folder)?, &name)?, is_directory)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn resolved(parts: &[&str], is_directory: bool) -> Result<String, String> {
        let parts = parts.iter().map(|part| (*part).to_owned()).collect();
        resolve(parts, is_directory).map_err(|error| error.to_string())
    }

    #[test]
    fn finds_addresses() {
        for (parts, uri) in [
            (&["file:///a/b"][..], "file:///a/b"),
            (&["file:///a/b/"], "file:///a/b"),
            (&["/a b/c%20#?.txt"], "file:///a%20b/c%2520%23%3F.txt"),
            (&["file:///a", "b c", "d%20"], "file:///a/b%20c/d%2520"),
            (&["file:///a%20b/", "/c/", "./d"], "file:///a%20b/c/d"),
            (&["file:///a/b", "../c"], "file:///a/c"),
            (&["/a", "../../.."], "file:///"),
            (&["/é👋"], "file:///%C3%A9%F0%9F%91%8B"),
            // Names don't have to be text.
            (&["file:///a%FF", "b"], "file:///a%FF/b"),
        ] {
            assert_eq!(resolved(parts, false).as_deref(), Ok(uri), "{parts:?}");
        }
        assert_eq!(resolved(&["/a"], true).as_deref(), Ok("file:///a/"));
        assert_eq!(resolved(&["/"], true).as_deref(), Ok("file:///"));
    }

    #[test]
    fn finds_paths() {
        for (uri, expected) in [
            ("file:///a%20b/c%2520%23%3F.txt", "/a b/c%20#?.txt"),
            ("file:///a%20b/c%20d/", "/a b/c d"),
            ("file:///%C3%A9%F0%9F%91%8B", "/é👋"),
            ("file:///", "/"),
        ] {
            assert_eq!(path(uri.to_owned()).unwrap(), expected, "{uri}");
        }
    }

    #[test]
    fn refuses_what_is_no_file() {
        for parts in [
            &[][..],
            &[""],
            &["a"],
            &["https://example.org/a"],
            &["file://example.org/a"],
            &["/a", "file:///b"],
        ] {
            assert!(resolved(parts, false).is_err(), "{parts:?}");
        }
    }

    #[test]
    fn keeps_names_in_their_folder() {
        let child = |name: &str| child("file:///a/".to_owned(), name.to_owned(), false).ok();
        assert_eq!(child("b c").as_deref(), Some("file:///a/b%20c"));
        for name in ["", ".", "..", "b/c", "/b", "b/"] {
            assert_eq!(child(name), None, "{name}");
        }
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn finds_paths() {
        for (uri, expected) in [
            ("file:///C:/Users/me/a%20b.txt", r"C:\Users\me\a b.txt"),
            ("file:///C:/Users/me/a%20b/", r"C:\Users\me\a b"),
            ("file:///C:/", r"C:\"),
            ("file://server/share/a%20b/", r"\\server\share\a b"),
        ] {
            assert_eq!(path(uri.to_owned()).unwrap(), expected, "{uri}");
        }
    }
}
