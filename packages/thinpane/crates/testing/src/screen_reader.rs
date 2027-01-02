//! Stands in for a screen reader, which knows what's in an app's windows.

use std::{
    collections::HashMap,
    future::Future,
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures_util::{StreamExt, future::try_join_all};
use tokio::{
    runtime::{Handle, Runtime},
    sync::{
        Notify,
        mpsc::{UnboundedReceiver, UnboundedSender, error::TryRecvError, unbounded_channel},
    },
    time::timeout,
};
use zbus::{
    Connection, Message, MessageStream,
    export::serde::Serialize,
    interface,
    zvariant::{DynamicDeserialize, DynamicType, OwnedObjectPath, Value},
};

use crate::{
    App,
    bus::{self, Address},
    elements::{Area, Element, Elements, Query, Role, State},
    keyring::{self, Answer, Keyring},
    notifications::{self, Notifications},
};

/// The programs that say where screen readers are and that apps introduce themselves to, and
/// the names their messages come from.
const LAUNCHER: (&str, &str) = ("org.a11y.Bus", ":1.1");
const REGISTRY: (&str, &str) = ("org.a11y.atspi.Registry", ":1.1");

const LAUNCHER_PATH: &str = "/org/a11y/bus";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const CACHE: &str = "/org/a11y/atspi/cache";

/// What screen readers can ask about.
const ACTION: &str = "org.a11y.atspi.Action";
const COMPONENT: &str = "org.a11y.atspi.Component";
const EDITABLE_TEXT: &str = "org.a11y.atspi.EditableText";
const TEXT: &str = "org.a11y.atspi.Text";
const VALUE: &str = "org.a11y.atspi.Value";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Areas can be in the window or on the screen.
const IN_WINDOW: u32 = 1;

/// How long the app has to answer.
const ANSWER_TIME: Duration = Duration::from_secs(10);

/// How the bus refers to an element: the program it's in and its path there.
type Reference = (String, OwnedObjectPath);

/// An element, the app, what the element is in and its place there, how many are in it, what
/// can be asked about it, its name, its role, its hint and its states.
type Item = (
    Reference,
    Reference,
    Reference,
    i32,
    i32,
    Vec<String>,
    String,
    u32,
    String,
    Vec<u32>,
);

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
struct Status(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    runs: bool,
    /// Those who asked, to tell them when it changes.
    asked: Vec<Connection>,
}

#[interface(name = "org.a11y.Status")]
impl Status {
    #[zbus(property)]
    fn is_enabled(&self, #[zbus(connection)] app: &Connection) -> bool {
        let mut known = self.0.lock().unwrap();
        known.asked.push(app.clone());
        known.runs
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

/// AccessKit introduces the app slightly before it listens to questions, and earlier ones
/// never get an answer.
async fn wait_for_answers(app: &Connection) {
    const PEER: Option<&str> = Some("org.freedesktop.DBus.Peer");
    let ask = || app.call_method(None::<&str>, "/", PEER, "Ping", &());
    while timeout(Duration::from_millis(100), ask()).await.is_err() {}
}

/// The programs on the bus of the desktop.
const SERVICES: &[bus::Service] = &[LAUNCHER, keyring::SERVICE, notifications::SERVICE];

/// A desktop where a screen reader can run, with a keyring, and that shows notifications.
pub(crate) struct Desktop {
    runtime: Runtime,
    status: Status,
    keyring: Keyring,
    notifications: Notifications,
    /// Where the app talks to screen readers.
    readers: UnboundedReceiver<ScreenReader>,
}

impl Desktop {
    /// Prepares a command to open its app there.
    pub fn new(command: &mut Command, keyring: Keyring) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("failed to start a thread");
        let desktop = Address::new();
        command.env(bus::VARIABLE, desktop.to_string());
        let listener = desktop.listen(&runtime);
        let accessibility = Address::new();
        let reader_listener = accessibility.listen(&runtime);
        let status = Status::default();
        let served = status.clone();
        let served_keyring = keyring.clone();
        let notifications = Notifications::default();
        let served_notifications = notifications.clone();
        runtime.spawn(async move {
            // Different parts of the app connect.
            let mut connections = Vec::new();
            loop {
                let connection = bus::accept(&listener, SERVICES, |builder| {
                    served_notifications
                        .serve(served_keyring.serve(builder)?)?
                        .serve_at(LAUNCHER_PATH, Launcher(accessibility.to_string()))?
                        .serve_at(LAUNCHER_PATH, served.clone())
                })
                .await;
                connections.push(connection);
            }
        });
        let (sender, readers) = unbounded_channel();
        let handle = runtime.handle().clone();
        runtime.spawn(async move {
            loop {
                let is_ready = Arc::new(Notify::new());
                let connection = bus::accept(&reader_listener, &[REGISTRY], |builder| {
                    builder.serve_at(ROOT, Registry(Arc::clone(&is_ready)))
                })
                .await;
                is_ready.notified().await;
                wait_for_answers(&connection).await;
                let (announce, announced) = unbounded_channel();
                tokio::spawn(collect_announcements(connection.clone(), announce));
                let _ = sender.send(ScreenReader {
                    runtime: handle.clone(),
                    app: connection,
                    announced: Arc::new(Mutex::new(announced)),
                });
            }
        });
        Self {
            runtime,
            status,
            keyring,
            notifications,
            readers,
        }
    }

    pub fn set_screen_reader(&self, runs: bool) {
        let changed = HashMap::from([("IsEnabled", Value::from(runs))]);
        let message = Message::signal(LAUNCHER_PATH, PROPERTIES, "PropertiesChanged")
            .unwrap()
            .sender(LAUNCHER.1)
            .unwrap()
            .build(&("org.a11y.Status", changed, Vec::<&str>::new()))
            .unwrap();
        let mut known = self.status.0.lock().unwrap();
        known.runs = runs;
        for app in &known.asked {
            // It may have ended.
            let _ = self.runtime.block_on(app.send(&message));
        }
    }

    pub fn keyring(&self) -> &Keyring {
        &self.keyring
    }

    /// Does what the user does when this app asks to unlock the keyring.
    pub fn answer_keyring(&self, app: &Connection, answer: Answer) {
        let sent = self.runtime.block_on(self.keyring.answer(app, answer));
        sent.expect("the app no longer waits for the keyring");
    }

    pub fn notifications(&self) -> &Notifications {
        &self.notifications
    }

    /// Does what the user does.
    pub fn dismiss_notification(&self, title: &str) {
        let dismissed = self.runtime.block_on(self.notifications.dismiss(title));
        let is_dismissed = dismissed.expect("the app no longer listens");
        assert!(is_dismissed, "{title:?} was closed meanwhile");
    }

    /// Does what the user does.
    pub fn click_notification(&self, title: &str, button: Option<&str>, token: &str) {
        let clicked = self.notifications.click(title, button, token);
        let clicked = self.runtime.block_on(clicked);
        let is_clicked = clicked.expect("the app no longer listens");
        let place = button.unwrap_or("outside its buttons");
        assert!(is_clicked, "{title:?} can't be clicked on {place:?}");
    }

    /// The one that was started, once the app has introduced itself.
    pub fn next_reader(&mut self) -> Option<ScreenReader> {
        self.readers.try_recv().ok()
    }
}

/// What a screen reader can do with an element.
#[derive(Debug, Clone, Copy)]
pub enum Act {
    Press,
    Focus,
    ScrollTo,
    Set(f64),
}

/// What screen readers read text by.
#[derive(Debug, Clone, Copy)]
pub enum By {
    Letter = 0,
    Word = 1,
    Line = 3,
}

/// Uses an app like a screen reader does, for tests of just that. Others use the app's own
/// mouse and keyboard, with [`App::click_on`] and [`App::type_into`].
#[derive(Clone)]
pub struct ScreenReader {
    runtime: Handle,
    app: Connection,
    /// Texts that should be read without the user asking, and changes to those in fields.
    announced: Arc<Mutex<UnboundedReceiver<String>>>,
}

impl ScreenReader {
    /// All that's in the windows. It fails if that changes meanwhile.
    pub fn read(&self) -> zbus::Result<Elements> {
        self.wait(self.elements())
    }

    /// Does something with the first element that a query is about.
    pub fn act(&self, query: impl Into<Query>, act: Act) -> zbus::Result<()> {
        let path = self.path(query)?;
        self.act_at(&path, act)
    }

    /// What's in front at a point in a window, in the pixels of the screen.
    pub(crate) fn element_at(
        &self,
        window: &OwnedObjectPath,
        (x, y): (i32, i32),
    ) -> zbus::Result<OwnedObjectPath> {
        let about = (x, y, IN_WINDOW);
        let ((_, path),): (Reference,) =
            self.wait(self.call(window, COMPONENT, "GetAccessibleAtPoint", &about))?;
        Ok(path)
    }

    pub(crate) fn act_at(&self, path: &OwnedObjectPath, act: Act) -> zbus::Result<()> {
        const ANYWHERE: u32 = 6;
        let is_done = self.wait(async {
            match act {
                Act::Press => self.call(path, ACTION, "DoAction", &(0,)).await,
                Act::Focus => self.call(path, COMPONENT, "GrabFocus", &()).await,
                Act::ScrollTo => self.call(path, COMPONENT, "ScrollTo", &(ANYWHERE,)).await,
                Act::Set(value) => {
                    let about = (VALUE, "CurrentValue", Value::from(value));
                    self.call::<_, ()>(path, PROPERTIES, "Set", &about).await?;
                    Ok(true)
                }
            }
        })?;
        assert!(is_done, "it doesn't do {act:?}");
        Ok(())
    }

    /// Asks something about the text of an element, by its name in AT-SPI.
    pub fn ask<A, R>(
        &self,
        query: impl Into<Query>,
        question: &'static str,
        about: &A,
    ) -> zbus::Result<R>
    where
        A: Serialize + DynamicType,
        R: for<'d> DynamicDeserialize<'d>,
    {
        let path = self.path(query)?;
        self.wait(self.call(&path, TEXT, question, about))
    }

    /// What's around an index in a text.
    pub fn read_by(&self, query: impl Into<Query>, by: By, index: i32) -> zbus::Result<String> {
        let about = (index, by as u32);
        let (text, _, _): (String, i32, i32) = self.ask(query, "GetStringAtOffset", &about)?;
        Ok(text)
    }

    pub fn text(&self, query: impl Into<Query>) -> zbus::Result<String> {
        self.ask(query, "GetText", &(0, -1))
    }

    pub fn cursor(&self, query: impl Into<Query>) -> zbus::Result<i32> {
        let path = self.path(query)?;
        self.wait(self.property(&path, TEXT, "CaretOffset"))
    }

    /// Returns false if the text can't be changed.
    pub fn set_text(&self, query: impl Into<Query>, text: &str) -> zbus::Result<bool> {
        let path = self.path(query)?;
        self.wait(self.call(&path, EDITABLE_TEXT, "SetTextContents", &(text,)))
    }

    /// Waits for a text that should be read without the user asking, or a change to one in a
    /// field, like `insert a`, `delete a` or `cursor at 1`.
    #[track_caller]
    pub fn wait_for_announcement(&self, app: &mut App, expected: &str) {
        let is_said = || self.announced.lock().unwrap().try_recv();
        app.run_until(
            || is_said().is_ok_and(|text| text == expected),
            || format!("{expected:?} isn't announced"),
        );
    }

    /// Whether the app still talks to it.
    pub(crate) fn is_connected(&self) -> bool {
        let mut announced = self.announced.lock().unwrap();
        loop {
            match announced.try_recv() {
                Ok(_) => {}
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    fn wait<T>(&self, answer: impl Future<Output = zbus::Result<T>>) -> zbus::Result<T> {
        let answer = async { timeout(ANSWER_TIME, answer).await };
        self.runtime.block_on(answer).unwrap_or_else(|_| {
            Err(zbus::Error::Failure(
                "the app doesn't answer screen readers".to_owned(),
            ))
        })
    }

    fn path(&self, query: impl Into<Query>) -> zbus::Result<OwnedObjectPath> {
        let query = query.into();
        match self.read()?.find(&query) {
            Some(element) => Ok(element.path.clone()),
            None => Err(zbus::Error::Failure(format!("there's no {query}"))),
        }
    }

    async fn call<A, R>(
        &self,
        path: &OwnedObjectPath,
        interface: &str,
        method: &str,
        about: &A,
    ) -> zbus::Result<R>
    where
        A: Serialize + DynamicType,
        R: for<'d> DynamicDeserialize<'d>,
    {
        let answer = self
            .app
            .call_method(Some(":1.2"), path, Some(interface), method, about)
            .await?;
        answer.body().deserialize()
    }

    async fn property<T>(&self, path: &OwnedObjectPath, of: &str, name: &str) -> zbus::Result<T>
    where
        T: TryFrom<Value<'static>>,
        T::Error: Into<zbus::zvariant::Error>,
    {
        let about = (of, name);
        let answer = self
            .app
            .call_method(Some(":1.2"), path, Some(PROPERTIES), "Get", &about)
            .await?;
        let body = answer.body();
        let value: Value = body.deserialize()?;
        let value = value.try_to_owned()?;
        T::try_from(value.into()).map_err(|error| zbus::Error::Variant(error.into()))
    }

    async fn elements(&self) -> zbus::Result<Elements> {
        const ITEMS: &str = "org.a11y.atspi.Cache";
        let cache = OwnedObjectPath::try_from(CACHE)?;
        let items: Vec<Item> = self.call(&cache, ITEMS, "GetItems", &()).await?;
        let root = OwnedObjectPath::try_from(ROOT)?;
        // By what they're in. The app itself is one of them.
        let mut children: HashMap<OwnedObjectPath, Vec<Item>> = HashMap::new();
        for item in items.into_iter().filter(|item| item.0.1 != root) {
            children.entry(item.2.1.clone()).or_default().push(item);
        }
        for siblings in children.values_mut() {
            // The next one is last.
            siblings.sort_by_key(|item| -item.3);
        }
        let windows = children.remove(&root).unwrap_or_default();
        let mut next: Vec<_> = windows.into_iter().map(|window| (0, window)).collect();
        let mut found = Vec::new();
        while let Some((depth, item)) = next.pop() {
            let inside = children.remove(&item.0.1).unwrap_or_default();
            next.extend(inside.into_iter().map(|child| (depth + 1, child)));
            found.push((depth, item));
        }
        let elements = found
            .into_iter()
            .map(|(depth, item)| self.element(depth, item));
        try_join_all(elements).await.map(Elements)
    }

    /// Finds what the item doesn't say. The area is in the pixels of the screen.
    async fn element(&self, depth: usize, item: Item) -> zbus::Result<Element> {
        let ((_, path), _, _, _, _, interfaces, name, role, hint, states) = item;
        let role = Role::from_number(role);
        let has = |interface: &str| interfaces.iter().any(|other| other == interface);
        // What the app announces isn't on screen.
        let ((x, y, width, height),): ((i32, i32, i32, i32),) = if has(COMPONENT) {
            self.call(&path, COMPONENT, "GetExtents", &(IN_WINDOW,))
                .await?
        } else {
            Default::default()
        };
        let value = if has(VALUE) {
            Some(self.property(&path, VALUE, "CurrentValue").await?)
        } else {
            None
        };
        // The name of others is their text.
        let content = if has(EDITABLE_TEXT) || role == Role::Terminal {
            Some(self.call(&path, TEXT, "GetText", &(0, -1)).await?)
        } else {
            None
        };
        // AccessKit numbers the windows in the order that they open.
        let window = path.as_str().split('/').rev().nth(1);
        let window = window.and_then(|number| number.parse().ok());
        Ok(Element {
            role,
            name,
            hint,
            states: State::all_in(&states),
            value,
            content,
            area: Area {
                x: x.into(),
                y: y.into(),
                width: width.into(),
                height: height.into(),
            },
            is_pressable: has(ACTION),
            window: window.unwrap_or_default(),
            depth,
            path,
        })
    }
}

async fn collect_announcements(app: Connection, announce: UnboundedSender<String>) {
    let mut messages = MessageStream::from(app);
    while let Some(Ok(message)) = messages.next().await {
        type Event<'a> = (&'a str, i32, i32, Value<'a>, HashMap<&'a str, Value<'a>>);
        let header = message.header();
        let body = message.body();
        let name = header.member().map(|name| name.as_str());
        let Some(name @ ("Announcement" | "TextChanged" | "TextCaretMoved")) = name else {
            continue;
        };
        let (kind, index, _, text, _): Event = body.deserialize().unwrap();
        let _ = announce.send(match name {
            "Announcement" => String::try_from(text).unwrap(),
            "TextChanged" => format!("{kind} {}", String::try_from(text).unwrap()),
            _ => format!("cursor at {index}"),
        });
    }
}
