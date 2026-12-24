//! Keeps files from the web on disk, for as long as HTTP allows. Several processes
//! can share a folder.

mod entry;

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::{self, Read, Write as _},
    path::{Path, PathBuf},
    process,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Response, header};
use http_cache_semantics::{AfterResponse, BeforeRequest, CacheOptions, CachePolicy};
use sha2::{Digest, Sha256};
use url::Url;

use crate::entry::Entry;

/// Names and values, like in a request or a response.
pub type Headers = [(String, String)];

/// How long an unfinished file can still be from a process that's writing it.
const LONGEST_WRITE: Duration = Duration::from_secs(60 * 60);

/// A folder of files. Nothing in it says where they're from, or how they were
/// asked for, because that can be secret.
pub struct Cache {
    folder: PathBuf,
    /// How many bytes it can take.
    limit: u64,
    /// About how many it takes, once that's known. Other processes add some too.
    size: Mutex<Option<u64>>,
}

/// What a file is stored under: a `GET` request.
#[derive(Debug, Clone)]
pub struct Key {
    request: http::Request<()>,
    name: String,
}

/// A file that was stored before.
#[derive(Debug, Clone)]
pub struct Found {
    pub file: Bytes,
    /// Whether it can be used without asking the server.
    pub is_fresh: bool,
    /// Headers that ask the server whether it changed. The answer is 304 if it
    /// didn't. Without any, it has to be downloaded again.
    pub validators: Vec<(String, String)>,
    policy: Box<CachePolicy>,
}

impl Key {
    /// Returns nothing if there can't be such a request.
    pub fn new(url: &str, headers: &Headers) -> Option<Self> {
        let mut url = Url::parse(url).ok()?;
        // The server doesn't get to know this part.
        url.set_fragment(None);
        let mut request = http::Request::get(url.as_str()).body(()).ok()?;
        let mut hash = Sha256::new_with_prefix(url.as_str());
        for (name, value) in headers {
            let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
            let value = HeaderValue::from_bytes(value.as_bytes()).ok()?;
            // Neither can have these characters.
            hash.update("\n");
            hash.update(&name);
            hash.update(":");
            hash.update(&value);
            request.headers_mut().append(name, value);
        }
        let mut name = String::new();
        for byte in hash.finalize() {
            let _ = write!(name, "{byte:02x}");
        }
        Some(Self { request, name })
    }
}

impl Cache {
    /// The folder doesn't have to exist. Nothing else may be in it.
    pub fn new(folder: PathBuf, limit: u64) -> Self {
        Self {
            folder,
            limit,
            size: Mutex::new(None),
        }
    }

    /// Finds a file, and keeps it longer than those that weren't used since.
    pub fn find(&self, key: &Key, now: SystemTime) -> Option<Found> {
        let path = self.folder.join(&key.name);
        let content = read(&path, now).ok()?;
        let Some(entry) = Entry::parse(content.into()) else {
            // Something else changed it, or the computer lost power.
            let _ = fs::remove_file(path);
            return None;
        };
        let policy = policy(key, entry.headers, entry.time);
        let (is_fresh, validators) = match policy.before_request(&key.request, now) {
            BeforeRequest::Fresh(_) => (true, Vec::new()),
            BeforeRequest::Stale { matches: false, .. } => return None,
            BeforeRequest::Stale { request, .. } => (false, validators(&request.headers)),
        };
        Some(Found {
            file: entry.file,
            is_fresh,
            validators,
            policy: Box::new(policy),
        })
    }

    /// Whether there's a file, even if it's too old.
    pub fn contains(&self, key: &Key) -> bool {
        self.folder.join(&key.name).is_file()
    }

    /// Stores what a server answered with status 200. Returns whether that's
    /// allowed, useful and done.
    pub fn store(&self, key: &Key, headers: &Headers, file: &[u8], now: SystemTime) -> bool {
        let headers = to_map(headers);
        // Cookies aren't part of the key, so another account would get it too.
        if varies_with(&headers, &["*", "cookie"]) {
            return false;
        }
        let policy = policy(key, headers.clone(), now);
        let can_be_checked =
            headers.contains_key(header::ETAG) || headers.contains_key(header::LAST_MODIFIED);
        let is_useful = can_be_checked || !policy.is_stale(now);
        policy.is_storable() && is_useful && self.write(key, &headers, file, now)
    }

    /// Keeps a file that the server says is still the same.
    pub fn renew(&self, key: &Key, found: &Found, headers: &Headers, now: SystemTime) {
        let mut response = Response::new(());
        *response.status_mut() = http::StatusCode::NOT_MODIFIED;
        *response.headers_mut() = to_map(headers);
        let renewed = found.policy.after_response(&key.request, &response, now);
        // Without this, it has to be checked the next time anyway.
        if let AfterResponse::NotModified(policy, response) = renewed
            && !policy.is_stale(now)
        {
            self.write(key, &response.headers, &found.file, now);
        }
    }

    fn write(&self, key: &Key, headers: &HeaderMap, file: &[u8], now: SystemTime) -> bool {
        let content = Entry::write(now, &only_needed(headers), file);
        let length = content.len() as u64;
        // One file shouldn't push out most others.
        if length > self.limit / 4 {
            return false;
        }
        if self.replace(&key.name, &content, now).is_err() {
            return false;
        }
        let mut size = self.size.lock().unwrap();
        let now_taken = size.map_or_else(|| self.measure(), |size| size + length);
        *size = Some(if now_taken > self.limit {
            self.shrink()
        } else {
            now_taken
        });
        true
    }

    /// Nobody ever sees half a file.
    fn replace(&self, name: &str, content: &[u8], now: SystemTime) -> io::Result<()> {
        static WRITTEN: AtomicU64 = AtomicU64::new(0);

        create_folder(&self.folder)?;
        let count = WRITTEN.fetch_add(1, Ordering::Relaxed);
        let unfinished = self
            .folder
            .join(format!("{name}.{}-{count}.new", process::id()));
        let write = || {
            let mut file = File::create(&unfinished)?;
            file.write_all(content)?;
            file.set_modified(now)?;
            drop(file);
            fs::rename(&unfinished, self.folder.join(name))
        };
        write().inspect_err(|_| {
            let _ = fs::remove_file(&unfinished);
        })
    }

    fn measure(&self) -> u64 {
        self.files().iter().map(|file| file.length).sum()
    }

    /// Removes the files that weren't used for the longest time, and some more than
    /// it has to so that it isn't needed for each new one. Returns how much is left.
    fn shrink(&self) -> u64 {
        let mut files = self.files();
        files.sort_by_key(|file| file.used);
        let mut size: u64 = files.iter().map(|file| file.length).sum();
        for file in files {
            if size <= self.limit / 10 * 9 {
                break;
            }
            // Another process may have done it already.
            let _ = fs::remove_file(file.path);
            size -= file.length;
        }
        size
    }

    /// Also removes what a crash left behind.
    fn files(&self) -> Vec<Stored> {
        let Ok(folder) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut files = Vec::new();
        for file in folder.flatten() {
            let path = file.path();
            let Ok(metadata) = file.metadata() else {
                continue;
            };
            let Ok(used) = metadata.modified() else {
                continue;
            };
            if path.extension().is_some_and(|extension| extension == "new") {
                if used.elapsed().is_ok_and(|age| age > LONGEST_WRITE) {
                    let _ = fs::remove_file(path);
                }
                continue;
            }
            files.push(Stored {
                path,
                length: metadata.len(),
                used,
            });
        }
        files
    }
}

struct Stored {
    path: PathBuf,
    length: u64,
    used: SystemTime,
}

fn read(path: &Path, now: SystemTime) -> io::Result<Vec<u8>> {
    // Windows only lets those who can write change the time.
    let mut file = File::options().read(true).write(true).open(path)?;
    let mut content = Vec::new();
    file.read_to_end(&mut content)?;
    // It only matters for which files go first.
    let _ = file.set_modified(now);
    Ok(content)
}

/// Only the user can look into it.
fn create_folder(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.recursive(true).create(path)
}

fn policy(key: &Key, headers: HeaderMap, time: SystemTime) -> CachePolicy {
    let mut response = Response::new(());
    *response.headers_mut() = headers;
    let options = CacheOptions {
        // It's for one user.
        shared: false,
        ..CacheOptions::default()
    };
    CachePolicy::new_options(&key.request, &response, time, options)
}

/// What says how long a file can be used. The others can be secret, like cookies.
fn only_needed(headers: &HeaderMap) -> HeaderMap {
    const NEEDED: [HeaderName; 8] = [
        header::AGE,
        header::CACHE_CONTROL,
        header::DATE,
        header::ETAG,
        header::EXPIRES,
        header::LAST_MODIFIED,
        header::PRAGMA,
        header::VARY,
    ];
    headers
        .iter()
        .filter(|(name, _)| NEEDED.contains(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .fold(HeaderMap::new(), |mut map, (name, value)| {
            map.append(name, value);
            map
        })
}

fn validators(headers: &HeaderMap) -> Vec<(String, String)> {
    [header::IF_NONE_MATCH, header::IF_MODIFIED_SINCE]
        .into_iter()
        .filter_map(|name| {
            let value = headers.get(&name)?.to_str().ok()?;
            Some((name.to_string(), value.to_owned()))
        })
        .collect()
}

fn varies_with(headers: &HeaderMap, names: &[&str]) -> bool {
    headers
        .get_all(header::VARY)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|value| {
            names
                .iter()
                .any(|name| value.trim().eq_ignore_ascii_case(name))
        })
}

/// Leaves out what isn't valid.
fn to_map(headers: &Headers) -> HeaderMap {
    headers
        .iter()
        .filter_map(|(name, value)| {
            let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
            Some((name, HeaderValue::from_bytes(value.as_bytes()).ok()?))
        })
        .fold(HeaderMap::new(), |mut map, (name, value)| {
            map.append(name, value);
            map
        })
}
