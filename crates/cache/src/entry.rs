use std::time::{Duration, SystemTime};

use bytes::{Buf, Bytes};
use http::{HeaderMap, HeaderName, HeaderValue};
use sha2::{Digest, Sha256};

/// Changes when the rest does.
const VERSION: &[u8] = b"thinpane cache 1\n";

/// What's in a file of the cache: the version, a hash of the rest, when the server
/// answered, how long its headers are, the headers and what it sent.
pub struct Entry {
    pub time: SystemTime,
    pub headers: HeaderMap,
    pub file: Bytes,
}

impl Entry {
    pub fn write(time: SystemTime, headers: &HeaderMap, file: &[u8]) -> Vec<u8> {
        let mut lines = Vec::new();
        for (name, value) in headers {
            lines.extend_from_slice(name.as_ref());
            lines.push(b':');
            lines.extend_from_slice(value.as_ref());
            lines.push(b'\n');
        }
        let seconds = time
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let mut rest = Vec::with_capacity(12 + lines.len() + file.len());
        rest.extend_from_slice(&seconds.to_le_bytes());
        rest.extend_from_slice(&(lines.len() as u32).to_le_bytes());
        rest.extend_from_slice(&lines);
        rest.extend_from_slice(file);
        [VERSION, &Sha256::digest(&rest), &rest].concat()
    }

    /// Returns nothing if it isn't exactly what was written.
    pub fn parse(content: Bytes) -> Option<Self> {
        let start = VERSION.len();
        if !content.starts_with(VERSION) || content.len() < start + 32 {
            return None;
        }
        let hash = content.slice(start..start + 32);
        let mut rest = content.slice(start + 32..);
        if Sha256::digest(&rest)[..] != hash[..] {
            return None;
        }
        let seconds = rest.try_get_u64_le().ok()?;
        let length = rest.try_get_u32_le().ok()? as usize;
        if length > rest.len() {
            return None;
        }
        let lines = rest.split_to(length);
        let mut headers = HeaderMap::new();
        for line in lines
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
        {
            let colon = line.iter().position(|byte| *byte == b':')?;
            headers.append(
                HeaderName::from_bytes(&line[..colon]).ok()?,
                HeaderValue::from_bytes(&line[colon + 1..]).ok()?,
            );
        }
        Some(Self {
            time: SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?,
            headers,
            file: rest,
        })
    }
}
