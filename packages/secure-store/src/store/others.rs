//! Systems whose keyring isn't used yet.

use super::{Error, Problem};

fn unavailable<T>() -> Result<T, Error> {
    Err(Error {
        problem: Problem::Unavailable,
        message: "secrets can only be kept on Linux so far".to_owned(),
    })
}

pub fn is_available() -> bool {
    false
}

pub fn get(_app: &str, _key: &str) -> Result<Option<String>, Error> {
    unavailable()
}

pub fn set(_app: &str, _key: &str, _value: &str) -> Result<(), Error> {
    unavailable()
}

pub fn delete(_app: &str, _key: &str) -> Result<(), Error> {
    unavailable()
}
