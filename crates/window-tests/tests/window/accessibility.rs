//! Checks what screen readers are told, by standing in for one.

use std::{
    collections::HashMap,
    fmt::Write,
    future::poll_fn,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use test_compositor::{App, Key};
use tokio::{
    runtime::Runtime,
    sync::Notify,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, error::TryRecvError, unbounded_channel},
};
use zbus::{
    Connection, Message, MessageStream, Proxy,
    export::futures_core::Stream,
    interface,
    proxy::CacheProperties,
    zvariant::{ObjectPath, OwnedObjectPath, Value},
};

use crate::bus::{self, Address};

/// The programs that say where screen readers are and that apps introduce themselves to, and
/// the names their messages come from.
const LAUNCHER: (&str, &str) = ("org.a11y.Bus", ":1.1");
const REGISTRY: (&str, &str) = ("org.a11y.atspi.Registry", ":1.1");

const LAUNCHER_PATH: &str = "/org/a11y/bus";
const ROOT: &str = "/org/a11y/atspi/accessible/root";

/// How the bus refers to a view: the program it's in and its path there.
type Reference = (String, OwnedObjectPath);

/// Says where the bus for screen readers is.
struct Launcher(String);

#[interface(name = "org.a11y.Bus")]
impl Launcher {
    fn get_address(&self) -> &str {
        &self.0
    }
}

/// Whether a screen reader runs.
#[derive(Clone, Default)]
struct Status {
    runs: Arc<AtomicBool>,
    /// Whether the app knows, and hears of changes.
    is_known: Arc<AtomicBool>,
}

#[interface(name = "org.a11y.Status")]
impl Status {
    #[zbus(property)]
    fn is_enabled(&self) -> bool {
        self.is_known.store(true, Ordering::Relaxed);
        self.runs.load(Ordering::Relaxed)
    }
}

/// The program that apps tell they're there. Before that, they don't answer.
struct Registry(Arc<Notify>);

#[interface(name = "org.a11y.atspi.Socket")]
impl Registry {
    fn embed(&self, app: Reference) -> Reference {
        self.0.notify_one();
        app
    }
}

/// A desktop where a screen reader can run.
struct Desktop {
    runtime: Runtime,
    status: Status,
    /// Where the app hears of that. Other parts of it connect as well, and ignore it.
    connections: Arc<Mutex<Vec<Connection>>>,
    /// Where it talks to screen readers.
    readers: UnboundedReceiver<(Connection, UnboundedReceiver<String>)>,
}

impl Desktop {
    fn open(app: &str, has_screen_reader: bool) -> (Self, App) {
        let desktop = Address::new(app);
        let accessibility = Address::new(app);
        let runtime = Runtime::new().unwrap();
        let listener = desktop.listen(&runtime);
        let reader_listener = accessibility.listen(&runtime);
        let (sender, readers) = unbounded_channel();
        let this = Self {
            runtime,
            status: Status::default(),
            connections: Arc::default(),
            readers,
        };
        this.status.runs.store(has_screen_reader, Ordering::Relaxed);
        let status = this.status.clone();
        let connections = Arc::clone(&this.connections);
        this.runtime.spawn(async move {
            loop {
                let connection = bus::accept(&listener, LAUNCHER, |builder| {
                    builder
                        .serve_at(LAUNCHER_PATH, Launcher(accessibility.to_string()))?
                        .serve_at(LAUNCHER_PATH, status.clone())
                })
                .await;
                connections.lock().unwrap().push(connection);
            }
        });
        this.runtime.spawn(async move {
            loop {
                let is_ready = Arc::new(Notify::new());
                let connection = bus::accept(&reader_listener, REGISTRY, |builder| {
                    builder.serve_at(ROOT, Registry(Arc::clone(&is_ready)))
                })
                .await;
                is_ready.notified().await;
                let (announce, announced) = unbounded_channel();
                tokio::spawn(collect_announcements(connection.clone(), announce));
                let _ = sender.send((connection, announced));
            }
        });
        (this, desktop.open(app, 200, 500))
    }

    /// Waits until the app tells the screen reader that it's there.
    #[track_caller]
    fn wait(&mut self, app: &mut App) -> ScreenReader<'_> {
        let mut reader = None;
        app.run_until(
            || {
                reader = self.readers.try_recv().ok();
                reader.is_some()
            },
            || "the app doesn't tell screen readers about itself".to_owned(),
        );
        let (app, announced) = reader.unwrap();
        ScreenReader {
            runtime: &self.runtime,
            app,
            announced,
        }
    }

    #[track_caller]
    fn start_screen_reader(&mut self, app: &mut App) -> ScreenReader<'_> {
        app.run_until(
            || self.status.is_known.load(Ordering::Relaxed),
            || "the app doesn't ask for screen readers".to_owned(),
        );
        self.set_screen_reader(true);
        self.wait(app)
    }

    fn set_screen_reader(&self, runs: bool) {
        self.status.runs.store(runs, Ordering::Relaxed);
        let changed = HashMap::from([("IsEnabled", Value::from(runs))]);
        let message = Message::signal(
            LAUNCHER_PATH,
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
        )
        .unwrap()
        .sender(LAUNCHER.1)
        .unwrap()
        .build(&("org.a11y.Status", changed, Vec::<&str>::new()))
        .unwrap();
        for app in &*self.connections.lock().unwrap() {
            // Some parts only had one question.
            let _ = self.runtime.block_on(app.send(&message));
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Act {
    Press,
    Focus,
    ScrollTo,
    Set(f64),
}

struct ScreenReader<'a> {
    runtime: &'a Runtime,
    app: Connection,
    /// Texts that should be read without the user asking.
    announced: UnboundedReceiver<String>,
}

impl ScreenReader<'_> {
    /// All that the window has, as a line for each view with its role, name and states. It
    /// fails if that changes meanwhile.
    fn read(&self) -> zbus::Result<String> {
        self.runtime.block_on(async {
            let mut text = String::new();
            for (depth, view) in self.views().await? {
                let _ = writeln!(
                    text,
                    "{}{}",
                    "  ".repeat(depth),
                    self.describe(&view).await?
                );
            }
            Ok(text)
        })
    }

    /// Where a view with this name is in the window: its left, top, width and height.
    fn find(&self, name: &str) -> zbus::Result<(i32, i32, i32, i32)> {
        self.runtime.block_on(async {
            const IN_WINDOW: u32 = 1;
            let path = self.path(name).await?;
            let component = self.proxy(&path, "org.a11y.atspi.Component").await?;
            let (area,) = component.call("GetExtents", &(IN_WINDOW,)).await?;
            Ok(area)
        })
    }

    /// Does what a screen reader can with a view of this name.
    fn act(&self, name: &str, action: Act) -> zbus::Result<()> {
        self.runtime.block_on(async {
            let path = self.path(name).await?;
            let is_done = match action {
                Act::Press => {
                    let view = self.proxy(&path, "org.a11y.atspi.Action").await?;
                    view.call("DoAction", &(0,)).await?
                }
                Act::Focus => {
                    let view = self.proxy(&path, "org.a11y.atspi.Component").await?;
                    view.call("GrabFocus", &()).await?
                }
                Act::ScrollTo => {
                    const ANYWHERE: u32 = 6;
                    let view = self.proxy(&path, "org.a11y.atspi.Component").await?;
                    view.call("ScrollTo", &(ANYWHERE,)).await?
                }
                Act::Set(value) => {
                    let view = self.proxy(&path, "org.a11y.atspi.Value").await?;
                    view.set_property("CurrentValue", value).await?;
                    true
                }
            };
            assert!(is_done, "{name} doesn't do {action:?}");
            Ok(())
        })
    }

    /// The first with this name.
    async fn path(&self, name: &str) -> zbus::Result<OwnedObjectPath> {
        for (_, path) in self.views().await? {
            let view = self.proxy(&path, "org.a11y.atspi.Accessible").await?;
            if view.get_property::<String>("Name").await? == name {
                return Ok(path);
            }
        }
        Err(zbus::Error::Failure(format!("nothing is called {name}")))
    }

    /// Waits until a line of what's in the window is this.
    #[track_caller]
    fn wait_for_line(&self, app: &mut App, expected: &str) {
        app.run_until(
            || {
                self.read()
                    .is_ok_and(|text| text.lines().any(|line| line.trim() == expected))
            },
            || format!("expected {expected} in:\n{}", self.read().unwrap()),
        );
    }

    /// How deep each is, and its path.
    async fn views(&self) -> zbus::Result<Vec<(usize, OwnedObjectPath)>> {
        let root = OwnedObjectPath::try_from(ROOT)?;
        let mut views = Vec::new();
        let windows = self.children(&root).await?;
        // The next one is last.
        let mut next: Vec<_> = windows.into_iter().map(|window| (0, window)).collect();
        while let Some((depth, path)) = next.pop() {
            let children = self.children(&path).await?;
            next.extend(children.into_iter().rev().map(|child| (depth + 1, child)));
            views.push((depth, path));
        }
        Ok(views)
    }

    async fn proxy<'a>(
        &self,
        path: &ObjectPath<'a>,
        interface: &'static str,
    ) -> zbus::Result<Proxy<'a>> {
        zbus::proxy::Builder::new(&self.app)
            .destination(":1.2")?
            .path(path.clone())?
            .interface(interface)?
            .cache_properties(CacheProperties::No)
            .build()
            .await
    }

    async fn children(&self, path: &ObjectPath<'_>) -> zbus::Result<Vec<OwnedObjectPath>> {
        let view = self.proxy(path, "org.a11y.atspi.Accessible").await?;
        let children: Vec<Reference> = view.call("GetChildren", &()).await?;
        Ok(children.into_iter().map(|(_, path)| path).collect())
    }

    async fn describe(&self, path: &ObjectPath<'_>) -> zbus::Result<String> {
        let view = self.proxy(path, "org.a11y.atspi.Accessible").await?;
        let role: u32 = view.call("GetRole", &()).await?;
        let name: String = view.get_property("Name").await?;
        let mut text = format!("{} {name:?}", role_name(role));
        let hint: String = view.get_property("Description").await?;
        if !hint.is_empty() {
            let _ = write!(text, " ({hint})");
        }
        let states: Vec<u32> = view.call("GetState", &()).await?;
        for (bit, name) in STATES {
            if states[bit / 32] & (1 << (bit % 32)) != 0 {
                let _ = write!(text, " {name}");
            }
        }
        if states[0] & (1 << ENABLED) == 0 {
            text.push_str(" disabled");
        }
        // Only some have one.
        let value = self.proxy(path, "org.a11y.atspi.Value").await?;
        if let Ok(now) = value.get_property::<f64>("CurrentValue").await {
            let _ = write!(text, " {now}");
        }
        Ok(text)
    }

    #[track_caller]
    fn wait_for(&self, app: &mut App, expected: &str) {
        app.run_until(
            || self.read().is_ok_and(|text| text == expected),
            || format!("expected:\n{expected}\ngot:\n{}", self.read().unwrap()),
        );
    }

    /// Waits for a text that should be read without the user asking.
    #[track_caller]
    fn wait_for_announcement(&mut self, app: &mut App, expected: &str) {
        app.run_until(
            || self.announced.try_recv().is_ok_and(|text| text == expected),
            || format!("{expected} isn't announced"),
        );
    }
}

async fn collect_announcements(app: Connection, announce: UnboundedSender<String>) {
    let mut messages = MessageStream::from(app);
    while let Some(Ok(message)) = poll_fn(|cx| Pin::new(&mut messages).poll_next(cx)).await {
        let header = message.header();
        if header
            .member()
            .is_some_and(|name| name.as_str() == "Announcement")
        {
            type Event<'a> = (&'a str, i32, i32, Value<'a>, HashMap<&'a str, Value<'a>>);
            let body = message.body();
            let (_, _, _, text, _): Event = body.deserialize().unwrap();
            let _ = announce.send(String::try_from(text).unwrap());
        }
    }
}

const ENABLED: usize = 8;

/// Some of what AT-SPI has, by their numbers.
const STATES: [(usize, &str); 10] = [
    (3, "busy"),
    (4, "checked"),
    (12, "focused"),
    (16, "modal"),
    (17, "multiline"),
    (20, "pressed"),
    (22, "selectable"),
    (23, "selected"),
    (32, "mixed"),
    (43, "read-only"),
];

fn role_name(role: u32) -> &'static str {
    match role {
        7 => "checkbox",
        16 => "dialog",
        23 => "window",
        27 => "image",
        29 => "text",
        31 => "list",
        32 => "list item",
        39 => "group",
        40 => "password",
        42 => "progress",
        43 => "button",
        62 => "toggle",
        79 => "field",
        51 => "slider",
        83 => "heading",
        88 => "link",
        _ => panic!("add role {role}"),
    }
}

#[test]
fn tells_screen_readers_what_is_shown() {
    let (mut desktop, mut app) = Desktop::open("Accessible", true);
    let mut reader = desktop.wait(&mut app);
    let shown = r#"window "Accessible" focused
  heading "Chats"
  text "Two new messages"
  button "Send, Paper plane" (To everyone)
  button "Close" disabled
  text "Not sent"
  text "Draft"
  group "Alice, Hello" selectable
    button "Call"
  list ""
    list item ""
      text "One"
  checkbox "Sound" checked
  toggle "Dark" pressed
  progress "Upload" busy 4
  text "Name"
  field "Name"
  field "" multiline read-only disabled
  password "Password"
  text "Shown"
"#;
    reader.wait_for(&mut app, shown);

    let (x, y, width, height) = reader.find("Send, Paper plane").unwrap();
    app.click((x + width / 2) as u32, (y + height / 2) as u32);
    reader.wait_for_announcement(&mut app, "Sent");
    reader.wait_for(
        &mut app,
        &shown
            .replace("Not sent", "Sent")
            .replace("  text \"Draft\"\n", "")
            .replace("selectable", "selectable selected")
            .replace("\"Sound\" checked", "\"Sound\" mixed")
            .replace("everyone)", "everyone) focused")
            .replace("\"Accessible\" focused", "\"Accessible\""),
    );
}

#[test]
fn tells_screen_readers_where_things_are() {
    let (mut desktop, mut app) = Desktop::open("AccessibleDialog", true);
    let reader = desktop.wait(&mut app);
    // The first and last are the neighbors of those in view, to scroll to them.
    reader.wait_for(
        &mut app,
        r#"window "AccessibleDialog" focused
  dialog "Pick one" modal
    group ""
      text "2"
      text "3"
      text "4"
      text "5"
      text "6"
"#,
    );
    assert_eq!(reader.find("Pick one").unwrap(), (10, 20, 80, 40));
    assert_eq!(reader.find("4").unwrap(), (10, 30, 80, 20));
    app.move_mouse(50, 40);
    app.turn_wheel(1);
    app.run_until(
        || reader.find("4").is_ok_and(|area| area.1 == 0),
        || format!("it's at {:?}", reader.find("4")),
    );
    // What comes into view can be read as well.
    app.turn_wheel(-2);
    reader.wait_for_line(&mut app, "text \"1\"");
}

#[test]
fn screen_readers_can_start_later() {
    let (mut desktop, mut app) = Desktop::open("AccessibleDialog", false);
    app.wait_for(|picture| !picture.is_blank());
    for _ in 0..2 {
        // The second one has to be told everything again.
        let reader = desktop.start_screen_reader(&mut app);
        app.run_until(
            || {
                let text = reader.read();
                text.is_ok_and(|text| text.contains("text \"3\"\n"))
            },
            || format!("it says {:?}", reader.read()),
        );
        let mut announced = reader.announced;
        desktop.set_screen_reader(false);
        app.run_until(
            || announced.try_recv() == Err(TryRecvError::Disconnected),
            || "the app is still connected".to_owned(),
        );
    }
}

#[test]
fn screen_readers_can_press() {
    let (mut desktop, mut app) = Desktop::open("Assisted", true);
    let reader = desktop.wait(&mut app);
    reader.wait_for_line(&mut app, "text \"Nothing\"");
    // The bold part belongs to the link, and links next to each other stay apart.
    let text = reader.read().unwrap();
    let links = r#"  link "Read the full termsHelp"
    link "the full terms"
    button "Help"
"#;
    assert!(text.contains(links), "{text}");
    for (name, expected) in [
        ("Press", "Pressed"),
        ("Tap", "Tapped"),
        ("Activate", "activate"),
        ("the full terms", "Terms"),
        ("Help", "Help"),
        ("Read the full termsHelp", "Text"),
    ] {
        reader.act(name, Act::Press).unwrap();
        reader.wait_for_line(&mut app, &format!("text {expected:?}"));
    }
    assert!(reader.act("Disabled", Act::Press).is_err());

    // Each in its own place in the line.
    let terms = reader.find("the full terms").unwrap();
    let help = reader.find("Help").unwrap();
    assert!(
        terms.0 > 20 && (terms.0 + terms.2 - help.0).abs() <= 1,
        "{terms:?} {help:?}"
    );
}

#[test]
fn screen_readers_can_change_values() {
    let (mut desktop, mut app) = Desktop::open("Assisted", true);
    let reader = desktop.wait(&mut app);
    reader.wait_for_line(&mut app, "slider \"Volume\" 5");
    reader.act("Volume", Act::Set(9.0)).unwrap();
    reader.wait_for_line(&mut app, "slider \"Volume\" 6");
    reader.act("Volume", Act::Set(0.0)).unwrap();
    reader.wait_for_line(&mut app, "slider \"Volume\" 5");
}

#[test]
fn screen_readers_can_move_the_focus() {
    let (mut desktop, mut app) = Desktop::open("Assisted", true);
    let reader = desktop.wait(&mut app);
    reader.wait_for_line(&mut app, "text \"Nothing\"");
    reader.act("Field", Act::Focus).unwrap();
    reader.wait_for_line(&mut app, "field \"Field\" focused");
    reader.wait_for_line(&mut app, "text \"Focused\"");

    // It's out of view.
    let top = reader.find("Field").unwrap().1;
    let wait_for_title = |app: &mut App| {
        app.run_until(
            || reader.find("Title").is_ok_and(|area| area.1 == top),
            || format!("it's at {:?}", reader.find("Title")),
        );
    };
    reader.act("Title", Act::ScrollTo).unwrap();
    wait_for_title(&mut app);

    // The app can do the same, also with what the keyboard can't get to.
    reader.act("To field", Act::Press).unwrap();
    reader.wait_for_line(&mut app, "field \"Field\" focused");
    reader.act("To title", Act::Press).unwrap();
    reader.wait_for_line(&mut app, "heading \"Title\" focused");
    wait_for_title(&mut app);
    app.press_key(&[], Key::Tab);
    reader.wait_for_line(&mut app, "button \"Next\" focused");
    reader.wait_for_line(&mut app, "text \"After\"");
}
