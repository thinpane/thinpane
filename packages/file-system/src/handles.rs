//! Files that stay open, to read and write parts of them.

use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    sync::{Arc, Mutex},
};

use serde::Deserialize;
use thinpane_native::{Bytes, Error};

use crate::{entries::explain, location::to_path};

/// JavaScript knows them by numbers. Those it doesn't close are closed when the app ends or
/// reloads.
#[derive(Clone, Default)]
pub struct Handles(Arc<Mutex<Open>>);

#[derive(Default)]
struct Open {
    last: u32,
    files: BTreeMap<u32, Arc<Mutex<File>>>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub enum Mode {
    #[serde(rename = "rw")]
    ReadWrite,
    #[serde(rename = "r")]
    Read,
    #[serde(rename = "w")]
    Write,
    /// Starts at the end.
    #[serde(rename = "wa")]
    Append,
    /// Empties it first.
    #[serde(rename = "wt")]
    Truncate,
}

impl Handles {
    pub fn open(&self, uri: String, mode: Mode) -> Result<u32, Error> {
        let path = to_path(&uri)?;
        let open = || {
            let mut file = OpenOptions::new()
                .read(matches!(mode, Mode::Read | Mode::ReadWrite))
                .write(mode != Mode::Read)
                .truncate(mode == Mode::Truncate)
                .open(&path)?;
            if file.metadata()?.is_dir() {
                return Err(io::ErrorKind::IsADirectory.into());
            }
            if mode == Mode::Append {
                file.seek(SeekFrom::End(0))?;
            }
            Ok(file)
        };
        let file = open().map_err(|error| explain("open", &path, &error))?;
        let mut handles = self.0.lock().unwrap();
        handles.last += 1;
        let id = handles.last;
        handles.files.insert(id, Arc::new(Mutex::new(file)));
        Ok(id)
    }

    /// What still reads or writes finishes first.
    pub fn close(&self, id: u32) -> Result<(), Error> {
        self.0.lock().unwrap().files.remove(&id);
        Ok(())
    }

    fn find(&self, id: u32) -> Option<Arc<Mutex<File>>> {
        self.0.lock().unwrap().files.get(&id).cloned()
    }

    fn with<T>(&self, id: u32, run: impl FnOnce(&mut File) -> io::Result<T>) -> Result<T, Error> {
        let file = self.find(id).ok_or("the file handle is closed")?;
        Ok(run(&mut file.lock().unwrap())?)
    }

    /// Fewer bytes if the file ends before.
    pub fn read(&self, id: u32, length: u64) -> Result<Bytes, Error> {
        self.with(id, |file| {
            let mut bytes = Vec::new();
            file.take(length).read_to_end(&mut bytes)?;
            Ok(bytes.into())
        })
    }

    pub fn write(&self, id: u32, bytes: Bytes) -> Result<(), Error> {
        self.with(id, |file| file.write_all(&bytes))
    }

    pub fn seek(&self, id: u32, offset: u64) -> Result<(), Error> {
        self.with(id, |file| file.seek(SeekFrom::Start(offset)).map(drop))
    }

    /// None if it's closed, like the size.
    pub fn offset(&self, id: u32) -> Result<Option<u64>, Error> {
        let Some(file) = self.find(id) else {
            return Ok(None);
        };
        Ok(Some(file.lock().unwrap().stream_position()?))
    }

    pub fn size(&self, id: u32) -> Result<Option<u64>, Error> {
        let Some(file) = self.find(id) else {
            return Ok(None);
        };
        Ok(Some(file.lock().unwrap().metadata()?.len()))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn reads_and_writes_parts() {
        let folder = tempdir().unwrap();
        let path = folder.path().join("a");
        let uri = || path.to_str().unwrap().to_owned();
        let handles = Handles::default();
        assert!(handles.open(uri(), Mode::ReadWrite).is_err());
        fs::write(&path, "abcdef").unwrap();

        let both = handles.open(uri(), Mode::ReadWrite).unwrap();
        assert_eq!(handles.read(both, 2).unwrap(), "ab");
        handles.write(both, Bytes::from_static(b"CD")).unwrap();
        assert_eq!(handles.offset(both).unwrap(), Some(4));
        assert_eq!(handles.read(both, 10).unwrap(), "ef");
        assert_eq!(handles.read(both, 10).unwrap(), "");
        handles.seek(both, 8).unwrap();
        handles.write(both, Bytes::from_static(b"!")).unwrap();
        assert_eq!(handles.size(both).unwrap(), Some(9));
        assert_eq!(fs::read(&path).unwrap(), b"abCDef\0\0!");

        handles.close(both).unwrap();
        assert!(handles.read(both, 1).is_err());
        assert_eq!(handles.offset(both).unwrap(), None);
        assert_eq!(handles.size(both).unwrap(), None);
    }

    #[test]
    fn follows_modes() {
        let folder = tempdir().unwrap();
        let path = folder.path().join("a");
        fs::write(&path, "abc").unwrap();
        let handles = Handles::default();
        let open = |mode| {
            handles
                .open(path.to_str().unwrap().to_owned(), mode)
                .unwrap()
        };
        let text = || Bytes::from_static(b"x");

        assert!(handles.write(open(Mode::Read), text()).is_err());
        assert!(handles.read(open(Mode::Write), 1).is_err());
        handles.write(open(Mode::Write), text()).unwrap();
        handles.write(open(Mode::Append), text()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"xbcx");
        handles.write(open(Mode::Truncate), text()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"x");
        let folder = folder.path().to_str().unwrap().to_owned();
        assert!(handles.open(folder, Mode::Read).is_err());
    }
}
