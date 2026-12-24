//! The bytes of JavaScript's blobs. JavaScript only knows their ids.

use std::{collections::HashMap, sync::Mutex};

use base64::{Engine, prelude::BASE64_STANDARD};
use bytes::Bytes;
use encoding_rs::{Encoding, UTF_8};

use crate::ffi::{BlobPart, BlobSlice};

#[derive(Default)]
pub struct Blobs(Mutex<Stored>);

#[derive(Default)]
struct Stored {
    by_id: HashMap<String, Bytes>,
    added: u64,
}

pub fn new_blobs() -> Box<Blobs> {
    Box::default()
}

impl Blobs {
    /// Returns the id of a new blob.
    pub fn add(&self, data: Vec<u8>) -> String {
        let mut stored = self.0.lock().unwrap();
        stored.added += 1;
        // JavaScript's own ids are UUIDs.
        let id = format!("native-{}", stored.added);
        stored.by_id.insert(id.clone(), data.into());
        id
    }

    /// The data stays as long as this does. It isn't copied.
    pub fn get(&self, blob: &BlobSlice) -> Result<Bytes, String> {
        let start = blob.offset as usize;
        let stored = self.0.lock().unwrap();
        stored
            .by_id
            .get(&blob.id)
            .and_then(|data| {
                let end = start.checked_add(blob.size as usize)?;
                (end <= data.len()).then(|| data.slice(start..end))
            })
            .ok_or_else(|| "The blob is closed or invalid.".to_owned())
    }

    /// Makes a blob of copies of other blobs and texts.
    pub fn join(&self, id: String, parts: Vec<BlobPart>) -> Result<(), String> {
        let mut data = Vec::new();
        for part in parts {
            if part.is_text {
                data.extend_from_slice(part.text.as_bytes());
            } else {
                data.extend_from_slice(&self.get(&part.blob)?);
            }
        }
        self.0.lock().unwrap().by_id.insert(id, data.into());
        Ok(())
    }

    /// Zero if there's no such blob.
    pub fn size(&self, id: &str) -> usize {
        self.0.lock().unwrap().by_id.get(id).map_or(0, Bytes::len)
    }

    pub fn remove(&self, id: &str) {
        self.0.lock().unwrap().by_id.remove(id);
    }

    /// Text that isn't in a known encoding is read as UTF-8.
    pub fn read_text(&self, blob: &BlobSlice, encoding: &str) -> Result<String, String> {
        let data = self.get(blob)?;
        let encoding = Encoding::for_label(encoding.as_bytes()).unwrap_or(UTF_8);
        let (text, _, _) = encoding.decode(&data);
        Ok(text.into_owned())
    }

    /// `kind` is the blob's MIME type, or empty.
    pub fn read_data_url(&self, blob: &BlobSlice, kind: &str) -> Result<String, String> {
        let data = self.get(blob)?;
        let kind = if kind.is_empty() {
            "application/octet-stream"
        } else {
            kind
        };
        // The first comma is where the data starts.
        let mut url = format!("data:{};base64,", kind.replace(',', "%2C"));
        BASE64_STANDARD.encode_string(data, &mut url);
        Ok(url)
    }
}
