//! Asks the desktop portal, which has the dialogs of the user's desktop.

mod parent;

use std::{
    collections::HashMap,
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use thinpane_native::Error;
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedValue, Value},
};

use super::Options;
use crate::location::to_path;
use parent::Parent;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// How a file can match a filter.
const MIME_TYPE: u32 = 1;

pub fn show(options: &Options) -> Result<Option<Vec<PathBuf>>, Error> {
    let connection = Connection::session()?;
    // Listens before it asks, so that no answer is missed. The portal says how to know the path.
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let token = format!("thinpane{}", COUNT.fetch_add(1, Ordering::Relaxed));
    let name = connection.unique_name().ok_or("the bus gave no name")?;
    let sender = name.trim_start_matches(':').replace('.', "_");
    let path = format!("{PORTAL_PATH}/request/{sender}/{token}");
    let request = Proxy::new(&connection, PORTAL, path, REQUEST)?;
    let mut answers = request.receive_signal("Response")?;

    let types = options.types();
    let filter = (
        types.join(", "),
        types
            .iter()
            .map(|kind| (MIME_TYPE, kind))
            .collect::<Vec<_>>(),
    );
    let folder = options.folder()?;
    let mut details = HashMap::from([
        ("handle_token", Value::from(&token)),
        ("multiple", options.is_multiple.into()),
        ("directory", options.is_directory.into()),
    ]);
    if !types.is_empty() {
        details.insert("filters", vec![filter].into());
    }
    if let Some(folder) = &folder {
        // It ends like texts in C.
        let bytes = [folder.as_os_str().as_bytes(), b"\0"].concat();
        details.insert("current_folder", bytes.into());
    }

    // Has to be kept for as long as the dialog is there.
    let parent = thinpane_native::window().and_then(|window| Parent::of(&window));
    let parent_name = parent.as_ref().map_or("", Parent::name);
    let chooser = "org.freedesktop.portal.FileChooser";
    let title = "";
    Proxy::new(&connection, PORTAL, PORTAL_PATH, chooser)?
        .call_method("OpenFile", &(parent_name, title, details))
        .map_err(|error| format!("failed to open a dialog: {error}"))?;

    let answer = answers.next().ok_or("the desktop closed the dialog")?;
    let body = answer.body();
    let (outcome, mut results): (u32, HashMap<String, OwnedValue>) = body.deserialize()?;
    if outcome != 0 {
        return Ok(None);
    }
    let uris = results.remove("uris").ok_or("the dialog gave no files")?;
    let uris = Vec::<String>::try_from(uris)?;
    uris.iter()
        .map(|uri| to_path(uri))
        .collect::<Result<_, _>>()
        .map(Some)
}
