//! What `Paths` does with text. It takes addresses and paths, also relative ones, and returns
//! what it was given.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use thinpane_native::Error;

use crate::location::{self, is_uri};

fn to_path(text: &str) -> Result<PathBuf, Error> {
    if is_uri(text) {
        location::to_path(text)
    } else {
        Ok(PathBuf::from(text))
    }
}

/// Like what it came from, which was a folder if it ended with a slash.
fn to_text(path: &Path, origin: &str, is_directory: bool) -> Result<String, Error> {
    if is_uri(origin) {
        location::to_uri(path, is_directory)
    } else if path.as_os_str().is_empty() {
        Ok(".".to_owned())
    } else {
        let slash = if is_directory && path.file_name().is_some() {
            "/"
        } else {
            ""
        };
        Ok(format!("{}{slash}", path.display()))
    }
}

pub fn join(parts: Vec<String>) -> Result<String, Error> {
    let mut parts = parts.into_iter().filter(|part| !part.is_empty());
    let first = parts.next().unwrap_or_default();
    let rest: Vec<_> = parts.collect();
    let path = location::append(&to_path(&first)?, &rest)?;
    let is_directory = rest.last().unwrap_or(&first).ends_with('/');
    to_text(&path, &first, is_directory)
}

pub fn normalize(path: String) -> Result<String, Error> {
    join(vec![path])
}

pub fn dirname(path: String) -> Result<String, Error> {
    let full = to_path(&path)?;
    to_text(full.parent().unwrap_or(&full), &path, false)
}

/// Without the ending, if it has it.
pub fn basename(path: String, ending: Option<String>) -> Result<String, Error> {
    let name = name(&to_path(&path)?);
    let short = ending.and_then(|ending| name.strip_suffix(&ending).map(str::to_owned));
    Ok(short.filter(|short| !short.is_empty()).unwrap_or(name))
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// With its dot.
pub fn extname(path: String) -> Result<String, Error> {
    Ok(extension(&to_path(&path)?))
}

fn extension(path: &Path) -> String {
    let extension = path.extension();
    extension.map_or_else(String::new, |extension| {
        format!(".{}", extension.to_string_lossy())
    })
}

pub fn is_absolute(path: String) -> Result<bool, Error> {
    Ok(is_uri(&path) || Path::new(&path).is_absolute())
}

/// How to get from one to the other.
pub fn relative(from: String, to: String) -> Result<String, Error> {
    let from = location::normalize(&to_path(&from)?);
    let to = location::normalize(&to_path(&to)?);
    let same = from
        .components()
        .zip(to.components())
        .take_while(|(from, to)| from == to)
        .count();
    let up = from.components().skip(same).map(|_| Component::ParentDir);
    let path: PathBuf = up.chain(to.components().skip(same)).collect();
    Ok(path.display().to_string())
}

/// What a path is made of, as in Node.
#[derive(Debug, PartialEq, Serialize)]
pub struct Parts {
    root: String,
    dir: String,
    base: String,
    ext: String,
    name: String,
}

pub fn parse(path: String) -> Result<Parts, Error> {
    let path = to_path(&path)?;
    let root: PathBuf = path
        .components()
        .take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
        .collect();
    let base = name(&path);
    let ext = extension(&path);
    Ok(Parts {
        root: root.display().to_string(),
        dir: path.parent().unwrap_or(&root).display().to_string(),
        name: base[..base.len() - ext.len()].to_owned(),
        base,
        ext,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn text(result: Result<String, Error>) -> String {
        result.unwrap()
    }

    #[test]
    fn joins() {
        for (parts, joined) in [
            (&["a", "b"][..], "a/b"),
            (&["/a/", "/b/", "../c.txt"], "/a/c.txt"),
            (&["../a", "..", "..", "b"], "../../b"),
            (&["a", "b/"], "a/b/"),
            (&["file:///a%20b", "c d"], "file:///a%20b/c%20d"),
            (&["file:///a", "b/"], "file:///a/b/"),
            (&["a", ".."], "."),
            (&[], "."),
        ] {
            let parts: Vec<_> = parts.iter().map(|part| (*part).to_owned()).collect();
            assert_eq!(text(join(parts.clone())), joined, "{parts:?}");
        }
    }

    #[test]
    fn splits() {
        let uri = || "file:///a%20b/c.tar.gz".to_owned();
        assert_eq!(text(dirname(uri())), "file:///a%20b");
        assert_eq!(text(basename(uri(), None)), "c.tar.gz");
        assert_eq!(text(basename(uri(), Some(".gz".to_owned()))), "c.tar");
        assert_eq!(text(extname(uri())), ".gz");
        for (path, folder, name, extension) in [
            ("a.txt", ".", "a.txt", ".txt"),
            ("/", "/", "", ""),
            ("/.hidden", "/", ".hidden", ""),
            ("a/b/", "a", "b", ""),
        ] {
            assert_eq!(text(dirname(path.to_owned())), folder, "{path}");
            assert_eq!(text(basename(path.to_owned(), None)), name, "{path}");
            assert_eq!(text(extname(path.to_owned())), extension, "{path}");
        }
        let parts = parse("file:///a%20b/c.txt".to_owned()).unwrap();
        let expected = Parts {
            root: "/".to_owned(),
            dir: "/a b".to_owned(),
            base: "c.txt".to_owned(),
            ext: ".txt".to_owned(),
            name: "c".to_owned(),
        };
        assert_eq!(parts, expected);
    }

    #[test]
    fn finds_ways() {
        for (from, to, way) in [
            ("/a/b", "/a/c/d", "../c/d"),
            ("file:///a", "file:///a/b%20c", "b c"),
            ("/a", "/a", ""),
            ("a/b", "a", ".."),
        ] {
            let found = relative(from.to_owned(), to.to_owned());
            assert_eq!(text(found), way, "{from} {to}");
        }
    }
}
