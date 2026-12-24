//! The bytes of JavaScript's blobs. JavaScript only knows their ids.

use std::{collections::HashMap, sync::Mutex};

use base64::{Engine, prelude::BASE64_STANDARD};
use encoding_rs::{Encoding, UTF_8};

use crate::ffi::{BlobPart, BlobSlice};

#[derive(Default)]
pub struct Blobs(Mutex<Stored>);

#[derive(Default)]
struct Stored {
    by_id: HashMap<String, Vec<u8>>,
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
        stored.by_id.insert(id.clone(), data);
        id
    }

    /// Makes a blob of copies of other blobs and texts.
    pub fn join(&self, id: String, parts: Vec<BlobPart>) -> Result<(), String> {
        let mut stored = self.0.lock().unwrap();
        let mut data = Vec::new();
        for part in parts {
            if part.is_text {
                data.extend_from_slice(part.text.as_bytes());
            } else {
                data.extend_from_slice(stored.get(&part.blob)?);
            }
        }
        stored.by_id.insert(id, data);
        Ok(())
    }

    /// Zero if there's no such blob.
    pub fn size(&self, id: &str) -> usize {
        self.0.lock().unwrap().by_id.get(id).map_or(0, Vec::len)
    }

    pub fn remove(&self, id: &str) {
        self.0.lock().unwrap().by_id.remove(id);
    }

    /// Text that isn't in a known encoding is read as UTF-8.
    pub fn read_text(&self, blob: &BlobSlice, encoding: &str) -> Result<String, String> {
        let stored = self.0.lock().unwrap();
        let encoding = Encoding::for_label(encoding.as_bytes()).unwrap_or(UTF_8);
        let (text, _, _) = encoding.decode(stored.get(blob)?);
        Ok(text.into_owned())
    }

    /// `kind` is the blob's MIME type, or empty.
    pub fn read_data_url(&self, blob: &BlobSlice, kind: &str) -> Result<String, String> {
        let stored = self.0.lock().unwrap();
        let data = stored.get(blob)?;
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

impl Stored {
    fn get(&self, blob: &BlobSlice) -> Result<&[u8], String> {
        let start = blob.offset as usize;
        self.by_id
            .get(&blob.id)
            .and_then(|data| data.get(start..start.checked_add(blob.size as usize)?))
            .ok_or_else(|| "The blob is closed or invalid.".to_owned())
    }
}
