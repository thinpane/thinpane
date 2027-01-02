//! Doesn't show any yet.

use thinpane_native::Error;

use crate::{Notification, Responses};

pub const IS_SUPPORTED: bool = false;

pub fn tell(_: &Responses) {}

pub fn show(_: Notification) -> Result<(), Error> {
    Err("notifications only work on Linux so far".into())
}

pub fn dismiss(_: &str) -> Result<(), Error> {
    Ok(())
}

pub fn dismiss_all() -> Result<(), Error> {
    Ok(())
}

pub fn presented() -> Vec<String> {
    Vec::new()
}
