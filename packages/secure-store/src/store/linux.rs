//! Uses the desktop's Secret Service, like GNOME Keyring or KWallet.

use std::collections::HashMap;

use secret_service::{
    EncryptionType,
    blocking::{Collection, Item, SecretService},
};

use super::{Error, Problem};

impl From<secret_service::Error> for Error {
    fn from(error: secret_service::Error) -> Self {
        match error {
            secret_service::Error::Prompt => Self {
                problem: Problem::Cancelled,
                message: "the user didn't unlock the keyring".to_owned(),
            },
            error => Self {
                problem: Problem::Other,
                message: format!("the keyring failed: {error}"),
            },
        }
    }
}

pub fn is_available() -> bool {
    connect().is_ok()
}

pub fn get(app: &str, key: &str) -> Result<Option<String>, Error> {
    let service = connect()?;
    let found = service.search_items(attributes(app, key))?;
    let Some(item) = found.unlocked.first().or(found.locked.first()) else {
        return Ok(None);
    };
    unlock(item)?;
    let value = String::from_utf8(item.get_secret()?).map_err(|_| Error {
        problem: Problem::Other,
        message: format!("{key} isn't text in the keyring"),
    })?;
    Ok(Some(value))
}

pub fn set(app: &str, key: &str, value: &str) -> Result<(), Error> {
    let service = connect()?;
    let collection = default_collection(&service)?;
    if collection.is_locked()? {
        collection.unlock()?;
    }
    // What the user sees in the keyring's own app.
    let label = format!("{app}: {key}");
    let replaces = true;
    collection.create_item(
        &label,
        attributes(app, key),
        value.as_bytes(),
        replaces,
        "text/plain",
    )?;
    Ok(())
}

pub fn delete(app: &str, key: &str) -> Result<(), Error> {
    let service = connect()?;
    let found = service.search_items(attributes(app, key))?;
    for item in found.unlocked.iter().chain(&found.locked) {
        unlock(item)?;
        item.delete()?;
    }
    Ok(())
}

/// Whatever goes wrong here, there's no keyring that can be used.
fn connect<'a>() -> Result<SecretService<'a>, Error> {
    let service = match SecretService::connect(EncryptionType::Dh) {
        // All of them have to know this one.
        Err(error) if is_unsupported(&error) => SecretService::connect(EncryptionType::Plain),
        service => service,
    };
    service.map_err(|error| Error {
        problem: Problem::Unavailable,
        message: format!("there's no keyring: {error}"),
    })
}

fn is_unsupported(error: &secret_service::Error) -> bool {
    let secret_service::Error::Zbus(zbus::Error::MethodError(name, ..)) = error else {
        return false;
    };
    name.as_str() == "org.freedesktop.DBus.Error.NotSupported"
}

/// What a secret is found by.
fn attributes<'a>(app: &'a str, key: &'a str) -> HashMap<&'a str, &'a str> {
    HashMap::from([("application", app), ("key", key)])
}

/// Where new secrets go. If the user has none yet, the keyring asks for its password.
fn default_collection<'a>(service: &'a SecretService<'a>) -> Result<Collection<'a>, Error> {
    match service.get_default_collection() {
        Err(secret_service::Error::NoResult) => {
            Ok(service.create_collection("Default keyring", "default")?)
        }
        collection => Ok(collection?),
    }
}

/// Has the user do it, if it's locked.
fn unlock(item: &Item) -> Result<(), Error> {
    if item.is_locked()? {
        item.unlock()?;
    }
    Ok(())
}
