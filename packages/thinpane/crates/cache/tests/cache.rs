//! Stores files in temporary folders.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use thinpane_cache::{Cache, Key};

const URL: &str = "https://example.com/a.png?token=secret";
const MINUTE: Duration = Duration::from_secs(60);

/// An empty folder.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn cache(name: &str) -> Cache {
    Cache::new(folder(name), 1_000_000)
}

fn headers(headers: &[(&str, &str)]) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

fn key(url: &str) -> Key {
    Key::new(url, &[]).unwrap()
}

fn files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect()
}

#[test]
fn keeps_files_until_they_expire() {
    let cache = cache("expire");
    let now = SystemTime::now();
    assert!(cache.find(&key(URL), now).is_none());
    assert!(!cache.contains(&key(URL)));
    let fresh = headers(&[("cache-control", "max-age=60"), ("etag", "\"1\"")]);
    assert!(cache.store(&key(URL), &fresh, b"file", now));
    assert!(cache.contains(&key(URL)));

    let found = cache.find(&key(URL), now + MINUTE / 2).unwrap();
    assert!(found.is_fresh);
    assert_eq!(found.file, "file");
    let found = cache.find(&key(URL), now + MINUTE * 2).unwrap();
    assert!(!found.is_fresh);
    assert_eq!(found.validators, headers(&[("if-none-match", "\"1\"")]));

    // It's still the same.
    cache.renew(&key(URL), &found, &fresh, now + MINUTE * 2);
    let found = cache.find(&key(URL), now + MINUTE * 5 / 2).unwrap();
    assert!(found.is_fresh);
    assert_eq!(found.file, "file");

    // It changed.
    assert!(cache.store(&key(URL), &fresh, b"new", now + MINUTE * 4));
    let found = cache.find(&key(URL), now + MINUTE * 4).unwrap();
    assert_eq!(found.file, "new");
}

#[test]
fn follows_the_rules() {
    let now = SystemTime::now();
    for (index, (answer, is_stored)) in [
        (&[("cache-control", "max-age=60")][..], true),
        (&[("cache-control", "private, max-age=60")], true),
        (&[("cache-control", "no-cache"), ("etag", "\"1\"")], true),
        (&[("last-modified", "Tue, 01 Dec 2020 00:00:00 GMT")], true),
        (&[("cache-control", "no-store, max-age=60")], false),
        // It would have to be downloaded again anyway.
        (&[], false),
        (&[("cache-control", "max-age=0")], false),
        // Depends on who's logged in.
        (
            &[("cache-control", "max-age=60"), ("vary", "Accept, Cookie")],
            false,
        ),
        (&[("cache-control", "max-age=60"), ("vary", "*")], false),
    ]
    .into_iter()
    .enumerate()
    {
        let cache = cache(&format!("rules-{index}"));
        let stored = cache.store(&key(URL), &headers(answer), b"file", now);
        assert_eq!(stored, is_stored, "{answer:?}");
        assert_eq!(
            cache.find(&key(URL), now).is_some(),
            is_stored,
            "{answer:?}"
        );
    }
}

#[test]
fn tells_requests_apart() {
    let cache = cache("requests");
    let now = SystemTime::now();
    let fresh = headers(&[("cache-control", "max-age=60")]);
    let with = |value| Key::new(URL, &headers(&[("Authorization", value)])).unwrap();
    assert!(cache.store(&with("one"), &fresh, b"1", now));
    assert!(cache.store(&with("two"), &fresh, b"2", now));
    assert_eq!(cache.find(&with("one"), now).unwrap().file, "1");
    assert_eq!(cache.find(&with("two"), now).unwrap().file, "2");
    assert!(cache.find(&key(URL), now).is_none());
    let with_fragment = Key::new(&format!("{URL}#a"), &headers(&[("authorization", "one")]));
    assert!(cache.find(&with_fragment.unwrap(), now).is_some());
    assert!(Key::new("not an address", &[]).is_none());
    assert!(Key::new(URL, &headers(&[("a", "b\nc")])).is_none());
}

#[test]
fn keeps_no_secrets() {
    let folder = folder("secrets");
    let cache = Cache::new(folder.clone(), 1_000_000);
    let answer = headers(&[
        ("cache-control", "max-age=60"),
        ("set-cookie", "a=secret"),
        ("content-location", "/a.png?token=secret"),
    ]);
    let key = Key::new(URL, &headers(&[("authorization", "secret")])).unwrap();
    assert!(cache.store(&key, &answer, b"file", SystemTime::now()));
    let files = files(&folder);
    assert_eq!(files.len(), 1);
    let content = fs::read(&files[0]).unwrap().escape_ascii().to_string();
    assert!(content.contains("max-age=60"), "{content}");
    for text in [&content, files[0].to_str().unwrap()] {
        assert!(
            !text.contains("secret=") && !text.contains("example"),
            "{text}"
        );
        assert!(
            !text.contains("a=secret") && !text.contains("token"),
            "{text}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}

#[test]
fn ignores_damaged_files() {
    let folder = folder("damaged");
    let cache = Cache::new(folder.clone(), 1_000_000);
    let now = SystemTime::now();
    let fresh = headers(&[("cache-control", "max-age=60")]);
    let damages: [fn(&mut Vec<u8>); 4] = [
        |content| content.truncate(content.len() - 1),
        |content| content.clear(),
        |content| *content.last_mut().unwrap() ^= 1,
        |content| content.truncate(20),
    ];
    for damage in damages {
        assert!(cache.store(&key(URL), &fresh, b"file", now));
        let path = files(&folder).remove(0);
        let mut content = fs::read(&path).unwrap();
        damage(&mut content);
        fs::write(&path, content).unwrap();
        assert!(cache.find(&key(URL), now).is_none());
        assert!(!path.exists());
    }
}

#[test]
fn removes_what_was_not_used() {
    let folder = folder("limit");
    let fresh = headers(&[("cache-control", "max-age=100000")]);
    let start = SystemTime::now();
    let url = |index: u32| key(&format!("https://example.com/{index}"));
    // Each of them takes a bit more than this.
    let file = vec![0; 10_000];
    // Two apps share it.
    let caches = [(); 2].map(|()| Cache::new(folder.clone(), 105_000));
    for index in 0..30 {
        let now = start + MINUTE * index;
        assert!(caches[index as usize % 2].store(&url(index), &fresh, &file, now));
        // The first one is used all the time.
        assert!(caches[0].find(&url(0), now).is_some(), "{index}");
        let size: u64 = files(&folder)
            .iter()
            .map(|path| fs::metadata(path).unwrap().len())
            .sum();
        // They only notice what the other one adds from time to time.
        assert!(size <= 210_000, "{size}");
    }
    let now = start + MINUTE * 30;
    assert!(caches[1].find(&url(29), now).is_some());
    assert!(caches[1].find(&url(1), now).is_none());

    // One that would push out most others isn't kept.
    assert!(!caches[0].store(&url(99), &fresh, &[0; 30_000], now));
}

#[test]
fn removes_what_a_crash_left() {
    let folder = folder("crash");
    fs::create_dir_all(&folder).unwrap();
    let hours_ago = SystemTime::now() - MINUTE * 120;
    for (name, time) in [("old.new", hours_ago), ("recent.new", SystemTime::now())] {
        let file = fs::File::create(folder.join(name)).unwrap();
        file.set_modified(time).unwrap();
    }
    let cache = Cache::new(folder.clone(), 1_000_000);
    let fresh = headers(&[("cache-control", "max-age=60")]);
    assert!(cache.store(&key(URL), &fresh, b"file", SystemTime::now()));
    assert!(!folder.join("old.new").exists());
    assert!(folder.join("recent.new").exists());
}
