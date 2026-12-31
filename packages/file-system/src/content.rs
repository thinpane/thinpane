//! Reads and writes whole files.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use md5::{Digest, Md5};
use serde::Deserialize;
use sha1::Sha1;
use sha2::{Sha256, Sha384, Sha512};
use thinpane_native::{Bytes, Error};

use crate::{entries::explain, location::to_path};

fn read(uri: &str) -> Result<Vec<u8>, Error> {
    let path = to_path(uri)?;
    fs::read(&path).map_err(|error| explain("read", &path, &error))
}

pub fn text(uri: String) -> Result<String, Error> {
    let path = to_path(&uri)?;
    fs::read_to_string(&path).map_err(|error| explain("read", &path, &error))
}

pub fn base64(uri: String) -> Result<String, Error> {
    Ok(BASE64_STANDARD.encode(read(&uri)?))
}

pub fn bytes(uri: String) -> Result<Bytes, Error> {
    Ok(read(&uri)?.into())
}

fn write(uri: &str, content: &[u8], append: bool) -> Result<(), Error> {
    let path = to_path(uri)?;
    let result = if append {
        let file = OpenOptions::new().append(true).create(true).open(&path);
        file.and_then(|mut file| file.write_all(content))
    } else {
        fs::write(&path, content)
    };
    result.map_err(|error| explain("write", &path, &error))
}

pub fn write_text(uri: String, text: String, append: bool) -> Result<(), Error> {
    write(&uri, text.as_bytes(), append)
}

pub fn write_base64(uri: String, text: String, append: bool) -> Result<(), Error> {
    write(&uri, &BASE64_STANDARD.decode(text)?, append)
}

pub fn write_bytes(uri: String, bytes: Bytes, append: bool) -> Result<(), Error> {
    write(&uri, &bytes, append)
}

#[derive(Deserialize)]
pub enum Algorithm {
    #[serde(rename = "MD5")]
    Md5,
    #[serde(rename = "SHA-1")]
    Sha1,
    #[serde(rename = "SHA-256")]
    Sha256,
    #[serde(rename = "SHA-384")]
    Sha384,
    #[serde(rename = "SHA-512")]
    Sha512,
}

/// In hexadecimal.
pub fn digest(uri: String, algorithm: Algorithm) -> Result<String, Error> {
    let path = to_path(&uri)?;
    let digest = match algorithm {
        Algorithm::Md5 => digest_with::<Md5>(&path),
        Algorithm::Sha1 => digest_with::<Sha1>(&path),
        Algorithm::Sha256 => digest_with::<Sha256>(&path),
        Algorithm::Sha384 => digest_with::<Sha384>(&path),
        Algorithm::Sha512 => digest_with::<Sha512>(&path),
    };
    digest.map_err(|error| explain("read", &path, &error))
}

fn digest_with<D: Digest>(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut digest = D::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            length => digest.update(&buffer[..length]),
        }
    }
    let digest = digest.finalize();
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(all(test, unix))]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn writes_and_reads() {
        let folder = tempdir().unwrap();
        let path = folder.path().join("a b");
        let uri = || path.to_str().unwrap().to_owned();
        assert!(text(uri()).is_err());
        write_text(uri(), "é".to_owned(), true).unwrap();
        write_base64(uri(), "YWI=".to_owned(), true).unwrap();
        assert_eq!(text(uri()).unwrap(), "éab");
        write_bytes(uri(), Bytes::from_static(&[0xff, 0]), false).unwrap();
        assert_eq!(bytes(uri()).unwrap(), &[0xff, 0][..]);
        assert_eq!(base64(uri()).unwrap(), "/wA=");
        // It isn't text any more.
        assert!(text(uri()).is_err());
        assert!(write_base64(uri(), "?".to_owned(), false).is_err());
        assert_eq!(bytes(uri()).unwrap(), &[0xff, 0][..]);
    }

    #[test]
    fn digests() {
        let folder = tempdir().unwrap();
        let path = folder.path().join("a");
        fs::write(&path, "abc").unwrap();
        for (algorithm, start) in [
            (Algorithm::Md5, "900150983cd24fb0"),
            (Algorithm::Sha1, "a9993e364706816a"),
            (Algorithm::Sha256, "ba7816bf8f01cfea"),
            (Algorithm::Sha384, "cb00753f45a35e8b"),
            (Algorithm::Sha512, "ddaf35a193617aba"),
        ] {
            let digest = digest(path.to_str().unwrap().to_owned(), algorithm).unwrap();
            assert!(digest.starts_with(start), "{digest}");
        }
    }
}
