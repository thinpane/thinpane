//! Checks what `@thinpane/file-system` does for JavaScript. Its own tests check the rest.

use std::{
    collections::HashMap,
    fs,
    sync::{Arc, Mutex},
};

use thinpane_testing::{
    App,
    bus::{self, Address},
};
use tokio::runtime::Runtime;
use zbus::{
    Connection, fdo, interface,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

use crate::{command, command_on, output};

const GREEN: [u8; 3] = [0, 255, 0];
const RED: [u8; 3] = [255, 0, 0];

/// The app's name for the system.
const ID: &str = "org.thinpane.window-tests";

#[track_caller]
fn assert_works(app: &mut App) {
    let picture = app.wait_for(|picture| [GREEN, RED].contains(&picture.pixel(50, 50)));
    assert_eq!(picture.pixel(50, 50), GREEN);
}

#[test]
fn reads_and_writes() {
    let home = output("files");
    let _ = fs::remove_dir_all(&home);
    let mut command = command("Files");
    command
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CACHE_HOME", home.join("cache"));
    assert_works(&mut App::launch(command, 100, 100, 1.0));
    // The app's own folders.
    assert!(home.join("data").join(ID).join("some notes").is_dir());
    let done = home.join("cache").join(ID).join("done");
    assert_eq!(fs::read_to_string(done).unwrap(), "done");
}

/// What the user does in a dialog.
enum Action {
    Pick(&'static [&'static str]),
    Cancel,
    /// There's no dialog.
    Fail,
}

/// The dialogs of a desktop.
#[derive(Clone)]
struct Dialogs {
    /// The last is the next.
    actions: Arc<Mutex<Vec<Action>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

/// For a dialog.
struct Asked {
    parent: String,
    options: HashMap<String, OwnedValue>,
}

impl Asked {
    fn is(&self, option: &str) -> bool {
        self.options[option] == OwnedValue::from(true)
    }
}

const PORTAL: (&str, &str) = ("org.freedesktop.portal.Desktop", ":1.1");
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

#[interface(name = "org.freedesktop.portal.FileChooser")]
impl Dialogs {
    async fn open_file(
        &self,
        parent: String,
        _title: &str,
        options: HashMap<String, OwnedValue>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<OwnedObjectPath> {
        let token = String::try_from(options["handle_token"].try_clone().unwrap()).unwrap();
        self.asked.lock().unwrap().push(Asked { parent, options });
        let action = self.actions.lock().unwrap().pop().unwrap();
        let (outcome, uris) = match action {
            Action::Pick(uris) => (0_u32, uris),
            Action::Cancel => (1, &[][..]),
            Action::Fail => return Err(fdo::Error::Failed("no dialogs today".to_owned())),
        };
        // The bus calls the app `:1.2`.
        let path = format!("{PORTAL_PATH}/request/1_2/{token}");
        let path = ObjectPath::try_from(path).unwrap();
        let results = HashMap::from([("uris", Value::from(uris))]);
        let message =
            zbus::Message::signal(&path, "org.freedesktop.portal.Request", "Response").unwrap();
        let message = message.sender(PORTAL.1).unwrap();
        let message = message.build(&(outcome, results)).unwrap();
        connection.send(&message).await.unwrap();
        Ok(path.into())
    }
}

#[test]
fn picks_in_dialogs() {
    let dialogs = Dialogs {
        actions: Arc::new(Mutex::new(vec![
            Action::Fail,
            Action::Fail,
            Action::Cancel,
            Action::Pick(&["file:///c%20d"]),
            Action::Cancel,
            Action::Pick(&["file:///a", "file:///b"]),
            Action::Pick(&["file:///home/a%20b.png"]),
        ])),
        asked: Arc::default(),
    };
    let address = Address::new();
    let runtime = Runtime::new().unwrap();
    let listener = address.listen(&runtime);
    let served = dialogs.clone();
    runtime.spawn(async move {
        let mut connections = Vec::new();
        loop {
            let connection = bus::accept(&listener, &[PORTAL], |builder| {
                builder.serve_at(PORTAL_PATH, served.clone())
            });
            connections.push(connection.await);
        }
    });
    let home = output("picked-files");
    let mut command = command_on(&address, "PickedFiles");
    command.env("XDG_DATA_HOME", &home);
    assert_works(&mut App::launch(command, 100, 100, 1.0));

    let asked = dialogs.asked.lock().unwrap();
    assert_eq!(asked.len(), 7);
    for asked in &*asked {
        let name = asked.parent.strip_prefix("wayland:");
        assert!(
            name.is_some_and(|name| !name.is_empty()),
            "{}",
            asked.parent
        );
    }
    let is_multiple: Vec<_> = asked.iter().map(|asked| asked.is("multiple")).collect();
    assert_eq!(
        is_multiple,
        [false, true, false, false, false, false, false]
    );
    let is_directory: Vec<_> = asked.iter().map(|asked| asked.is("directory")).collect();
    assert_eq!(is_directory, [false, false, false, true, true, true, false]);

    let filters = asked[1].options["filters"].try_clone().unwrap();
    let filters = Vec::<(String, Vec<(u32, String)>)>::try_from(filters).unwrap();
    let types = ["image/*", "application/pdf"].map(|kind| (1, kind.to_owned()));
    assert_eq!(
        filters,
        [(
            types.each_ref().map(|(_, kind)| kind.as_str()).join(", "),
            types.to_vec()
        )]
    );
    let folder = asked[1].options["current_folder"].try_clone().unwrap();
    let expected = format!("{}\0", home.join(ID).display());
    assert_eq!(Vec::<u8>::try_from(folder).unwrap(), expected.into_bytes());
    for other in [0, 2, 3, 4, 5, 6] {
        assert!(!asked[other].options.contains_key("filters"));
    }
}
