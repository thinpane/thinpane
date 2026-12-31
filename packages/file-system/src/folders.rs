//! The folders that an app has for its files.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use thinpane_native::Error;

use crate::{entries::explain, location::to_uri};

/// The app's own folder in one that all apps share, which is made if it isn't there.
fn own(shared: Option<PathBuf>) -> Result<PathBuf, Error> {
    let folder = shared
        .ok_or("the system has no folder for it")?
        .join(thinpane_native::app_id());
    fs::create_dir_all(&folder).map_err(|error| explain("create", &folder, &error))?;
    Ok(folder)
}

pub fn cache() -> Result<String, Error> {
    to_uri(&own(dirs::cache_dir())?, true)
}

/// Not the user's documents, but what the app keeps.
pub fn document() -> Result<String, Error> {
    to_uri(&own(dirs::data_dir())?, true)
}

/// Where the program is, with the files that come with it.
pub fn bundle() -> Result<String, Error> {
    let program = env::current_exe()?;
    to_uri(program.parent().unwrap_or(Path::new("/")), true)
}

pub fn total_space() -> Result<u64, Error> {
    Ok(fs4::total_space(own(dirs::data_dir())?)?)
}

pub fn available_space() -> Result<u64, Error> {
    Ok(fs4::available_space(own(dirs::data_dir())?)?)
}
