//! Keeps each secret in a file that Windows encrypts for the user. The Credential Manager only
//! has room for 2560 bytes.

#[path = "windows/encryption.rs"]
mod encryption;

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::{self, ErrorKind, Write as _},
    path::{Path, PathBuf},
};

use super::{Error, Problem};

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self {
            problem: Problem::Other,
            message: format!("the secret can't be read or saved: {error}"),
        }
    }
}

pub fn is_available() -> bool {
    dirs::data_local_dir().is_some()
}

pub fn get(app: &str, key: &str) -> Result<Option<String>, Error> {
    read(&folder(app)?, key)
}

pub fn set(app: &str, key: &str, value: &str) -> Result<(), Error> {
    write(&folder(app)?, key, value)
}

pub fn delete(app: &str, key: &str) -> Result<(), Error> {
    remove(&folder(app)?, key)
}

fn folder(app: &str) -> Result<PathBuf, Error> {
    // The files of this folder stay on this computer, as only it can decrypt them.
    let shared = dirs::data_local_dir().ok_or_else(|| Error {
        problem: Problem::Unavailable,
        message: "the user has no folder for the data of apps".to_owned(),
    })?;
    Ok(shared.join(app).join("secrets"))
}

/// Names of files don't tell `a` from `A`, and can't be `con`. These can be any key.
fn file_name(key: &str) -> String {
    key.bytes().fold(String::new(), |mut name, byte| {
        write!(name, "{byte:02x}").expect("texts take anything");
        name
    })
}

fn read(folder: &Path, key: &str) -> Result<Option<String>, Error> {
    let encrypted = match fs::read(folder.join(file_name(key))) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        encrypted => encrypted?,
    };
    let value = encryption::decrypt(&encrypted)?;
    let value = String::from_utf8(value).map_err(|error| io::Error::other(error.utf8_error()))?;
    Ok(Some(value))
}

fn write(folder: &Path, key: &str, value: &str) -> Result<(), Error> {
    let encrypted = encryption::encrypt(value.as_bytes())?;
    fs::create_dir_all(folder)?;
    // The old value stays until all of the new one is there.
    let path = folder.join(file_name(key));
    let new = path.with_extension("new");
    let mut file = File::create(&new)?;
    file.write_all(&encrypted)?;
    file.sync_all()?;
    drop(file);
    Ok(fs::rename(new, path)?)
}

fn remove(folder: &Path, key: &str) -> Result<(), Error> {
    match fs::remove_file(folder.join(file_name(key))) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => Ok(result?),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn keeps_secrets() {
        let parent = TempDir::new().unwrap();
        let folder = parent.path().join("secrets");
        assert_eq!(read(&folder, "a").unwrap(), None);
        remove(&folder, "a").unwrap();

        let long = "aé€😀".repeat(1000);
        write(&folder, "a", "old").unwrap();
        write(&folder, "a", &long).unwrap();
        write(&folder, "A", "").unwrap();
        write(&folder, "con", "other").unwrap();
        assert_eq!(read(&folder, "a").unwrap(), Some(long));
        assert_eq!(read(&folder, "A").unwrap().as_deref(), Some(""));
        assert_eq!(read(&folder, "con").unwrap().as_deref(), Some("other"));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);

        remove(&folder, "a").unwrap();
        assert_eq!(read(&folder, "a").unwrap(), None);
    }

    #[test]
    fn encrypts_them() {
        let folder = TempDir::new().unwrap();
        write(folder.path(), "a", "some secret").unwrap();
        let file = folder.path().join(file_name("a"));
        let content = fs::read(&file).unwrap();
        assert!(!content.windows(6).any(|part| part == b"secret"));

        // As when the user's password was reset. It can still be replaced.
        fs::write(&file, "something else").unwrap();
        assert!(read(folder.path(), "a").is_err());
        write(folder.path(), "a", "new").unwrap();
        assert_eq!(read(folder.path(), "a").unwrap().as_deref(), Some("new"));
    }
}
