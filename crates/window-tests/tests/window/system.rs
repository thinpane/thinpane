//! Checks how apps get along with the desktop around them.

use std::{fs, os::unix::fs::PermissionsExt, process::Command};

use test_compositor::{App, Board, Key};
use tokio::{
    net::UnixListener,
    runtime::Runtime,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};
use zbus::{Connection, Guid, Message, connection::Builder, fdo, interface, zvariant::Value};

use crate::{BUNDLE, clipboard::has_length, open, output};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// What the settings call these.
const DARK: u32 = 1;
const LIGHT: u32 = 2;

/// The name that messages from the desktop's settings come from.
const SETTINGS: &str = ":1.1";

const SETTINGS_PATH: &str = "/org/freedesktop/portal/desktop";

/// Stands in for the bus that programs of a desktop talk over, with the app as the
/// only other one on it.
struct Bus;

#[interface(name = "org.freedesktop.DBus")]
impl Bus {
    fn hello(&self) -> &str {
        ":1.2"
    }

    fn add_match(&self, _rule: &str) {}

    fn remove_match(&self, _rule: &str) {}

    fn get_name_owner(&self, name: &str) -> fdo::Result<&str> {
        match name {
            "org.freedesktop.portal.Desktop" => Ok(SETTINGS),
            _ => Err(fdo::Error::NameHasNoOwner(name.to_owned())),
        }
    }
}

struct Settings {
    /// When the app starts.
    color_scheme: u32,
}

#[interface(name = "org.freedesktop.portal.Settings")]
impl Settings {
    fn read(&self, namespace: &str, key: &str) -> fdo::Result<Value<'_>> {
        match (namespace, key) {
            ("org.freedesktop.appearance", "color-scheme") => {
                // It's a variant in another.
                let value = Value::from(self.color_scheme);
                Ok(Value::Value(Box::new(value)))
            }
            _ => Err(fdo::Error::Failed("no such setting".to_owned())),
        }
    }

    fn read_one(&self, namespace: &str, key: &str) -> fdo::Result<Value<'_>> {
        match (namespace, key) {
            ("org.gnome.desktop.interface", "gtk-enable-primary-paste") => Ok(false.into()),
            _ => Err(fdo::Error::Failed("no such setting".to_owned())),
        }
    }
}

/// A desktop that the app gets its settings from.
struct Desktop {
    color_schemes: UnboundedSender<u32>,
    _runtime: Runtime,
}

impl Desktop {
    /// Opens an app on a desktop with this color scheme.
    fn open(name: &str, color_scheme: u32) -> (Self, App) {
        let path = output(&format!("{name}.bus"));
        let _ = fs::remove_file(&path);
        let runtime = Runtime::new().unwrap();
        let listener = {
            let _context = runtime.enter();
            UnixListener::bind(&path).unwrap()
        };
        let (color_schemes, changes) = unbounded_channel();
        runtime.spawn(serve_settings(listener, color_scheme, changes));
        let desktop = Self {
            color_schemes,
            _runtime: runtime,
        };

        let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
        command.arg(&*BUNDLE).arg(name);
        command.env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", path.display()),
        );
        (desktop, App::launch(command, 200, 240, 1.0))
    }

    fn change_color_scheme(&self, color_scheme: u32) {
        self.color_schemes.send(color_scheme).unwrap();
    }
}

async fn serve_settings(
    listener: UnixListener,
    color_scheme: u32,
    mut changes: UnboundedReceiver<u32>,
) {
    // The first connection is the one that follows the color scheme.
    let app = accept(&listener, color_scheme).await;
    tokio::spawn(async move {
        let mut others = Vec::new();
        loop {
            others.push(accept(&listener, color_scheme).await);
        }
    });
    while let Some(color_scheme) = changes.recv().await {
        let change = (
            "org.freedesktop.appearance",
            "color-scheme",
            Value::from(color_scheme),
        );
        let interface = "org.freedesktop.portal.Settings";
        let message = Message::signal(SETTINGS_PATH, interface, "SettingChanged")
            .unwrap()
            .sender(SETTINGS)
            .unwrap()
            .build(&change)
            .unwrap();
        app.send(&message).await.unwrap();
    }
}

async fn accept(listener: &UnixListener, color_scheme: u32) -> Connection {
    let (stream, _) = listener.accept().await.unwrap();
    Builder::unix_stream(stream)
        .server(Guid::generate())
        .unwrap()
        .p2p()
        .serve_at("/org/freedesktop/DBus", Bus)
        .unwrap()
        .serve_at(SETTINGS_PATH, Settings { color_scheme })
        .unwrap()
        .build()
        .await
        .unwrap()
}

#[test]
fn follows_dark_mode() {
    let (desktop, mut app) = Desktop::open("ColorScheme", DARK);
    // It never shows the wrong color first.
    let first = app.wait_for(|picture| [BLUE, RED].contains(&picture.pixel(50, 50)));
    assert_eq!(first.pixel(50, 50), BLUE);
    desktop.change_color_scheme(LIGHT);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    desktop.change_color_scheme(DARK);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
}

/// GNOME turns it off with a setting.
#[test]
fn pastes_with_the_middle_button_if_the_desktop_does() {
    let (_desktop, mut app) = Desktop::open("CopiedFields", LIGHT);
    app.wait_for(has_length(7));
    app.offer(Board::Selection, "ab");
    app.offer(Board::Clipboard, "c");
    app.middle_click(95, 10);
    app.press_key(&[Key::Ctrl], Key::V);
    // Only the second one is pasted.
    app.wait_for(has_length(8));
}

#[test]
fn is_light_without_a_desktop() {
    open("ColorScheme", 100, 100).wait_for(|picture| picture.pixel(50, 50) == RED);
}

#[test]
fn knows_whether_it_has_the_keyboard() {
    let mut app = open("Focus", 100, 100);
    app.wait_for(|picture| [BLUE, GREEN].contains(&picture.pixel(50, 50)));
    app.focus(false);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.focus(true);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
}

#[test]
fn opens_links() {
    // The only programs the app finds. They stand in for the desktop's.
    let programs = output("programs");
    fs::create_dir_all(&programs).unwrap();
    let opened = output("opened");
    let _ = fs::remove_file(&opened);
    let write = |name: &str, script: &str| {
        let path = programs.join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    write(
        "xdg-open",
        &format!(
            r#"case "$1" in missing:*) exit 3;; esac; echo "$1" >> '{}'"#,
            opened.display()
        ),
    );
    write(
        "xdg-mime",
        r#"[ "$*" = "query default x-scheme-handler/mailto" ] && echo mail.desktop"#,
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&*BUNDLE).arg("Links");
    command.env("PATH", &programs);
    let mut app = App::launch(command, 300, 100, 1.0);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.click(150, 50);
    app.wait_for(|picture| picture.pixel(150, 50) == RED);
    app.click(250, 50);
    app.wait_for(|picture| picture.pixel(250, 50) == GREEN);
    assert_eq!(
        fs::read_to_string(opened).unwrap(),
        "https://example.org/a%20b\n"
    );
}
