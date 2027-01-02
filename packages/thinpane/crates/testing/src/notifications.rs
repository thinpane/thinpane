//! Stands in for the program that shows notifications, so that the user never sees those of
//! tests.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use zbus::{
    Connection, Message,
    connection::Builder,
    interface,
    zvariant::{OwnedValue, Value},
};

/// The program, and the name its messages come from.
pub(crate) const SERVICE: (&str, &str) = ("org.freedesktop.Notifications", ":1.1");

const PATH: &str = "/org/freedesktop/Notifications";

/// Why one was closed.
const BY_USER: u32 = 2;
const BY_APP: u32 = 3;

/// A notification that the user sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// Who it's from.
    pub app_name: String,
    pub app_id: Option<String>,
    pub title: String,
    pub body: String,
    /// The address of a file.
    pub image: Option<String>,
    /// None if the desktop decides.
    pub sound: Option<bool>,
    /// 0 is low, 1 normal and 2 critical.
    pub urgency: Option<u8>,
}

/// Those that are there.
#[derive(Clone, Default)]
pub(crate) struct Notifications(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    /// How many there ever were.
    count: u32,
    shown: Vec<Shown>,
}

struct Shown {
    id: u32,
    /// Who hears what happens to it.
    app: Connection,
    notification: Notification,
}

impl Notifications {
    pub fn serve(&self, builder: Builder<'static>) -> zbus::Result<Builder<'static>> {
        builder.serve_at(PATH, self.clone())
    }

    pub fn shown(&self) -> Vec<Notification> {
        let known = self.0.lock().unwrap();
        let shown = known.shown.iter();
        shown.map(|shown| shown.notification.clone()).collect()
    }

    /// Does what the user does. Returns false if there's none with this title.
    pub async fn dismiss(&self, title: &str) -> zbus::Result<bool> {
        let closed = self.take(|shown| shown.notification.title == title);
        let Some(closed) = closed else {
            return Ok(false);
        };
        closed.tell(BY_USER).await?;
        Ok(true)
    }

    fn take(&self, is_meant: impl Fn(&Shown) -> bool) -> Option<Shown> {
        let mut known = self.0.lock().unwrap();
        let index = known.shown.iter().position(is_meant)?;
        Some(known.shown.remove(index))
    }
}

impl Shown {
    async fn tell(&self, reason: u32) -> zbus::Result<()> {
        let message = Message::signal(PATH, SERVICE.0, "NotificationClosed")?
            .sender(SERVICE.1)?
            .build(&(self.id, reason))?;
        self.app.send(&message).await
    }
}

#[interface(name = "org.freedesktop.Notifications")]
impl Notifications {
    fn get_capabilities(&self) -> &[&str] {
        &["actions", "body", "body-markup", "persistence", "sound"]
    }

    #[expect(clippy::too_many_arguments, reason = "the desktop's are like this")]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        _icon: &str,
        title: String,
        body: &str,
        _actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        _time: i32,
        #[zbus(connection)] app: &Connection,
    ) -> u32 {
        let text = |name| hints.get(name).and_then(|hint| <&str>::try_from(hint).ok());
        let is_silent = hints
            .get("suppress-sound")
            .is_some_and(|hint| **hint == Value::from(true));
        let notification = Notification {
            app_name,
            app_id: text("desktop-entry").map(str::to_owned),
            title,
            body: without_markup(body),
            image: text("image-path").map(str::to_owned),
            sound: if is_silent {
                Some(false)
            } else {
                text("sound-name").map(|_| true)
            },
            urgency: hints.get("urgency").and_then(|hint| hint.try_into().ok()),
        };
        let mut known = self.0.lock().unwrap();
        let mut shown = known.shown.iter_mut();
        if let Some(shown) = shown.find(|shown| shown.id == replaces_id) {
            shown.notification = notification;
            return replaces_id;
        }
        known.count += 1;
        let id = known.count;
        known.shown.push(Shown {
            id,
            app: app.clone(),
            notification,
        });
        id
    }

    async fn close_notification(&self, id: u32) {
        if let Some(closed) = self.take(|shown| shown.id == id) {
            // The app may have ended.
            let _ = closed.tell(BY_APP).await;
        }
    }
}

/// What the user reads.
fn without_markup(text: &str) -> String {
    let mut plain = String::new();
    let mut is_tag = false;
    for letter in text.chars() {
        match letter {
            '<' => is_tag = true,
            '>' if is_tag => is_tag = false,
            _ if !is_tag => plain.push(letter),
            _ => {}
        }
    }
    plain
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
