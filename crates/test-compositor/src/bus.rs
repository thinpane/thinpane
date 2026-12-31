//! Stands in for the bus that programs of a desktop talk over, with the app as the only
//! other one on it.

use std::{
    fmt::{self, Display, Formatter},
    os::linux::net::SocketAddrExt,
    os::unix::net::{self, SocketAddr},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use tokio::{net::UnixListener, runtime::Runtime};
use zbus::{Connection, Guid, connection::Builder, fdo, interface};

/// The variable that tells apps where their bus is.
pub const VARIABLE: &str = "DBUS_SESSION_BUS_ADDRESS";

/// Where a bus is, as [`VARIABLE`] has it. No two are the same.
pub struct Address(String);

impl Address {
    #[expect(clippy::new_without_default, reason = "each is another one")]
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        Self(format!("thinpane-test-{}-{number}", process::id()))
    }

    pub fn listen(&self, runtime: &Runtime) -> UnixListener {
        // It isn't a file, so nothing is left of it.
        let address = SocketAddr::from_abstract_name(&self.0).unwrap();
        let listener = net::UnixListener::bind_addr(&address).unwrap();
        listener.set_nonblocking(true).unwrap();
        let _context = runtime.enter();
        UnixListener::from_std(listener).unwrap()
    }
}

impl Display for Address {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "unix:abstract={}", self.0)
    }
}

/// A program, and the name its messages come from.
pub type Service = (&'static str, &'static str);

struct Bus {
    /// Other programs on it, and the names their messages come from.
    services: &'static [Service],
}

#[interface(name = "org.freedesktop.DBus")]
impl Bus {
    fn hello(&self) -> &str {
        ":1.2"
    }

    fn add_match(&self, _rule: &str) {}

    fn remove_match(&self, _rule: &str) {}

    fn get_name_owner(&self, name: &str) -> fdo::Result<&str> {
        let service = self.services.iter().find(|(service, _)| *service == name);
        service
            .map(|(_, owner)| *owner)
            .ok_or_else(|| fdo::Error::NameHasNoOwner(name.to_owned()))
    }
}

/// Waits for the app to connect. `add` is for the interfaces of the services.
pub async fn accept(
    listener: &UnixListener,
    services: &'static [Service],
    add: impl FnOnce(Builder<'static>) -> zbus::Result<Builder<'static>>,
) -> Connection {
    let (stream, _) = listener.accept().await.unwrap();
    let builder = Builder::unix_stream(stream)
        .server(Guid::generate())
        .unwrap()
        .p2p()
        .serve_at("/org/freedesktop/DBus", Bus { services })
        .unwrap();
    add(builder).unwrap().build().await.unwrap()
}
