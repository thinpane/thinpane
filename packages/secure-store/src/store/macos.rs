//! Uses the Keychain.

use security_framework::{
    base,
    os::macos::keychain::SecKeychain,
    passwords::{delete_generic_password, get_generic_password, set_generic_password},
};

use super::{Error, Problem};

// Names of Apple's.
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_NO_DEFAULT_KEYCHAIN: i32 = -25307;
const ERR_SEC_USER_CANCELED: i32 = -128;

impl From<base::Error> for Error {
    fn from(error: base::Error) -> Self {
        Self {
            problem: match error.code() {
                ERR_SEC_USER_CANCELED => Problem::Cancelled,
                ERR_SEC_NO_DEFAULT_KEYCHAIN => Problem::Unavailable,
                _ => Problem::Other,
            },
            message: format!("the Keychain failed: {error}"),
        }
    }
}

pub fn is_available() -> bool {
    SecKeychain::default().is_ok()
}

pub fn get(app: &str, key: &str) -> Result<Option<String>, Error> {
    let value = match get_generic_password(app, key) {
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => return Ok(None),
        value => value?,
    };
    let value = String::from_utf8(value).map_err(|_| Error {
        problem: Problem::Other,
        message: format!("{key} isn't text in the Keychain"),
    })?;
    Ok(Some(value))
}

pub fn set(app: &str, key: &str, value: &str) -> Result<(), Error> {
    Ok(set_generic_password(app, key, value.as_bytes())?)
}

pub fn delete(app: &str, key: &str) -> Result<(), Error> {
    match delete_generic_password(app, key) {
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
        result => Ok(result?),
    }
}
