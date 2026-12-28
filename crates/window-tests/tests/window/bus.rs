//! Stands in for the bus that programs of a desktop talk over, with the app as the only
//! other one on it.

use std::{
    fmt::{self, Display, Formatter},
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

use test_compositor::App;
use tokio::{net::UnixListener, runtime::Runtime};
use zbus::{Connection, Guid, connection::Builder, fdo, interface};

use crate::{BUNDLE, output};

/// What programs have to know to find a bus.
pub struct Address(PathBuf);

impl Address {
    pub fn new(name: &str) -> Self {
        // Tests that open the same app run at the same time.
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        Self(output(&format!("{name}-{number}.bus")))
    }

    pub fn listen(&self, runtime: &Runtime) -> UnixListener {
        let _ = fs::remove_file(&self.0);
        let _context = runtime.enter();
        UnixListener::bind(&self.0).unwrap()
    }

    /// Opens an app of a desktop that has this bus.
    pub fn open(&self, app: &str, width: i32, height: i32) -> App {
        self.open_in("en_US", app, width, height)
    }

    /// The same for a user with another language.
    pub fn open_in(&self, language: &str, app: &str, width: i32, height: i32) -> App {
        let mut command = self.command(app);
        command.env("LANGUAGE", language);
        App::launch(command, width, height, 1.0)
    }

    pub fn command(&self, app: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
        command.arg(&*BUNDLE).arg(app);
        command.env("DBUS_SESSION_BUS_ADDRESS", self.to_string());
        command
    }
}

impl Display for Address {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "unix:path={}", self.0.display())
    }
}

struct Bus {
    /// Another program on it, and the name its messages come from.
    service: (&'static str, &'static str),
}

#[interface(name = "org.freedesktop.DBus")]
impl Bus {
    fn hello(&self) -> &str {
        ":1.2"
    }

    fn add_match(&self, _rule: &str) {}

    fn remove_match(&self, _rule: &str) {}

    fn get_name_owner(&self, name: &str) -> fdo::Result<&str> {
        let (service, owner) = self.service;
        if name == service {
            Ok(owner)
        } else {
            Err(fdo::Error::NameHasNoOwner(name.to_owned()))
        }
    }
}

/// Waits for the app to connect. `add` is for the interfaces of the service.
pub async fn accept(
    listener: &UnixListener,
    service: (&'static str, &'static str),
    add: impl FnOnce(Builder<'static>) -> zbus::Result<Builder<'static>>,
) -> Connection {
    let (stream, _) = listener.accept().await.unwrap();
    let builder = Builder::unix_stream(stream)
        .server(Guid::generate())
        .unwrap()
        .p2p()
        .serve_at("/org/freedesktop/DBus", Bus { service })
        .unwrap();
    add(builder).unwrap().build().await.unwrap()
}
