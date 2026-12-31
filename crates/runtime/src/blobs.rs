//! The bytes of JavaScript's blobs. JavaScript only knows their ids.

use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use bytes::Bytes;
use cxx::UniquePtr;
use encoding_rs::{Encoding, UTF_8};
use url::form_urlencoded;

use crate::{
    ffi::{self, BlobPart, BlobSlice},
    promises::TextPromise,
};

/// The blobs of a runtime. Clones share them.
#[derive(Clone, Default)]
pub struct Blobs(Arc<Mutex<Stored>>);

#[derive(Default)]
struct Stored {
    by_id: HashMap<String, Blob>,
    added: u64,
}

/// What a blob, or a part of one, consists of. Clones share it.
#[derive(Debug, Clone)]
pub enum Blob {
    Memory(Bytes),
    /// These bytes of a file, which are only read when they're needed.
    File(Arc<Path>, Range<u64>),
}

impl Blob {
    pub fn size(&self) -> u64 {
        match self {
            Self::Memory(data) => data.len() as u64,
            Self::File(_, range) => range.end - range.start,
        }
    }

    /// A range that has to be within it.
    fn slice(&self, part: Range<u64>) -> Self {
        match self {
            Self::Memory(data) => Self::Memory(data.slice(part.start as usize..part.end as usize)),
            Self::File(path, range) => Self::File(
                path.clone(),
                range.start + part.start..range.start + part.end,
            ),
        }
    }

    /// Waits for the disk if it's in a file.
    pub fn read(self) -> Result<Bytes, String> {
        match self {
            Self::Memory(data) => Ok(data),
            Self::File(path, range) => read_part(&path, range)
                .map(Bytes::from)
                .map_err(|error| format!("Failed to read {}: {error}", path.display())),
        }
    }

    /// Reads it without keeping this thread waiting for the disk.
    fn read_for(
        self,
        promise: UniquePtr<ffi::TextPromise>,
        convert: impl FnOnce(&[u8]) -> String + Send + 'static,
    ) {
        let promise = TextPromise(promise);
        let is_in_file = matches!(self, Self::File(..));
        let read = move || promise.settle(self.read().map(|data| convert(&data)));
        if is_in_file {
            blocking::unblock(read).detach();
        } else {
            read();
        }
    }
}

fn read_part(path: &Path, range: Range<u64>) -> io::Result<Vec<u8>> {
    // Opening something else could wait forever.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("it isn't a file"));
    }
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(range.start))?;
    let length = range.end - range.start;
    let mut data = Vec::new();
    file.take(length).read_to_end(&mut data)?;
    if (data.len() as u64) < length {
        return Err(io::Error::other("it became shorter"));
    }
    Ok(data)
}

impl Blobs {
    /// Returns the id of a new blob.
    pub fn add(&self, data: Vec<u8>) -> String {
        self.store(Blob::Memory(data.into()))
    }

    /// Returns the id and size of a new blob with what's in a file. If that can't be read,
    /// the size is 0, and whoever reads the blob gets the error.
    pub fn add_file(&self, path: PathBuf) -> (String, u64) {
        let metadata = fs::metadata(&path).ok();
        let size = metadata
            .filter(|metadata| metadata.is_file())
            .map_or(0, |metadata| metadata.len());
        (self.store(Blob::File(path.into(), 0..size)), size)
    }

    fn store(&self, blob: Blob) -> String {
        let mut stored = self.0.lock().unwrap();
        stored.added += 1;
        // JavaScript's own ids are UUIDs.
        let id = format!("native-{}", stored.added);
        stored.by_id.insert(id.clone(), blob);
        id
    }

    /// Data in memory stays as long as this does. It isn't copied.
    pub fn get(&self, blob: &BlobSlice) -> Result<Blob, String> {
        let start = blob.offset as u64;
        let stored = self.0.lock().unwrap();
        stored
            .by_id
            .get(&blob.id)
            .and_then(|data| {
                let end = start.checked_add(blob.size as u64)?;
                (end <= data.size()).then(|| data.slice(start..end))
            })
            .ok_or_else(|| "The blob is closed or invalid.".to_owned())
    }

    /// Finds the data of an address from JavaScript's `URL.createObjectURL`, which
    /// looks like `blob:id?offset=0&size=1`.
    pub fn open(&self, address: &str) -> Result<Blob, String> {
        let blob = parse(address).ok_or("its address is wrong")?;
        self.get(&blob)
    }

    /// Makes a blob of copies of other blobs and texts.
    pub fn join(&self, id: String, parts: Vec<BlobPart>) -> Result<(), String> {
        let mut data = Vec::new();
        for part in parts {
            if part.is_text {
                data.extend_from_slice(part.text.as_bytes());
            } else {
                data.extend_from_slice(&self.get(&part.blob)?.read()?);
            }
        }
        self.0
            .lock()
            .unwrap()
            .by_id
            .insert(id, Blob::Memory(data.into()));
        Ok(())
    }

    /// How much memory a blob takes.
    pub fn memory(&self, id: &str) -> usize {
        match self.0.lock().unwrap().by_id.get(id) {
            Some(Blob::Memory(data)) => data.len(),
            _ => 0,
        }
    }

    pub fn remove(&self, id: &str) {
        self.0.lock().unwrap().by_id.remove(id);
    }

    /// Text that isn't in a known encoding is read as UTF-8.
    pub fn read_text(
        &self,
        blob: &BlobSlice,
        encoding: String,
        promise: UniquePtr<ffi::TextPromise>,
    ) {
        self.read_for(blob, promise, move |data| {
            let encoding = Encoding::for_label(encoding.as_bytes()).unwrap_or(UTF_8);
            encoding.decode(data).0.into_owned()
        });
    }

    /// `kind` is the blob's MIME type, or empty.
    pub fn read_data_url(
        &self,
        blob: &BlobSlice,
        kind: String,
        promise: UniquePtr<ffi::TextPromise>,
    ) {
        self.read_for(blob, promise, move |data| {
            let kind = if kind.is_empty() {
                "application/octet-stream"
            } else {
                &kind
            };
            // The first comma is where the data starts.
            let mut url = format!("data:{};base64,", kind.replace(',', "%2C"));
            BASE64_STANDARD.encode_string(data, &mut url);
            url
        });
    }

    fn read_for(
        &self,
        blob: &BlobSlice,
        promise: UniquePtr<ffi::TextPromise>,
        convert: impl FnOnce(&[u8]) -> String + Send + 'static,
    ) {
        match self.get(blob) {
            Ok(blob) => blob.read_for(promise, convert),
            Err(reason) => TextPromise(promise).settle(Err(reason)),
        }
    }
}

fn parse(address: &str) -> Option<BlobSlice> {
    let (id, parameters) = address.strip_prefix("blob:")?.split_once('?')?;
    let number = |name| {
        form_urlencoded::parse(parameters.as_bytes())
            .find(|(other, _)| other == name)?
            .1
            .parse()
            .ok()
    };
    Some(BlobSlice {
        id: id.to_owned(),
        offset: number("offset")?,
        size: number("size")?,
    })
}
