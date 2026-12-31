//! Stands in for the program with the user's secrets, so that apps never get to the real one.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use zbus::{
    Connection, Message, ObjectServer,
    connection::Builder,
    fdo, interface,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

/// The program, and the name its messages come from.
pub(crate) const SERVICE: (&str, &str) = ("org.freedesktop.secrets", ":1.1");

const PATH: &str = "/org/freedesktop/secrets";
const SESSION: &str = "/org/freedesktop/secrets/session/1";
/// The only one.
const COLLECTION: &str = "/org/freedesktop/secrets/collection/login";
const PROMPT: &str = "/org/freedesktop/secrets/prompt/1";
/// Where there's no object.
const NOTHING: &str = "/";

type Attributes = HashMap<String, String>;

/// The session, what it's encrypted with, the value and its type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

/// The user's secrets, in memory. It starts empty and unlocked. Apps that get the same one, or a
/// clone of it, find what the others saved, as when an app starts again.
#[derive(Clone, Default)]
pub struct Keyring(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    is_missing: bool,
    is_locked: bool,
    /// By the number in their path.
    items: HashMap<usize, Item>,
    /// How many there ever were.
    count: usize,
    /// The app that waits for the user.
    asking: Option<Connection>,
}

struct Item {
    attributes: Attributes,
    value: Vec<u8>,
}

/// What the user does when an app needs a locked keyring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Unlock,
    Cancel,
}

impl Keyring {
    /// A desktop without any.
    pub fn missing() -> Self {
        let keyring = Self::default();
        keyring.0.lock().unwrap().is_missing = true;
        keyring
    }

    /// Apps have to ask the user the next time, who answers with
    /// [`App::answer_keyring`](crate::App::answer_keyring).
    pub fn lock(&self) {
        self.0.lock().unwrap().is_locked = true;
    }

    pub(crate) fn serve(&self, mut builder: Builder<'static>) -> zbus::Result<Builder<'static>> {
        builder = builder
            .serve_at(PATH, Service(self.clone()))?
            .serve_at(COLLECTION, Collection(self.clone()))?
            .serve_at(PROMPT, Prompt(self.clone()))?;
        for &number in self.0.lock().unwrap().items.keys() {
            builder = builder.serve_at(item_path(number), self.item(number))?;
        }
        Ok(builder)
    }

    /// Returns the app that waits for an answer, once.
    pub(crate) fn take_question(&self) -> Option<Connection> {
        self.0.lock().unwrap().asking.take()
    }

    pub(crate) async fn answer(&self, app: &Connection, answer: Answer) -> zbus::Result<()> {
        if answer == Answer::Unlock {
            self.0.lock().unwrap().is_locked = false;
        }
        let is_dismissed = answer == Answer::Cancel;
        let message = Message::signal(PROMPT, "org.freedesktop.Secret.Prompt", "Completed")?
            .sender(SERVICE.1)?
            .build(&(is_dismissed, Value::from("")))?;
        app.send(&message).await
    }

    fn item(&self, number: usize) -> ItemObject {
        ItemObject {
            keyring: self.clone(),
            number,
        }
    }

    fn is_locked(&self) -> bool {
        self.0.lock().unwrap().is_locked
    }

    fn check_unlocked(&self) -> fdo::Result<()> {
        if self.is_locked() {
            return Err(fdo::Error::AccessDenied("the keyring is locked".to_owned()));
        }
        Ok(())
    }

    fn find(&self, attributes: &Attributes) -> Vec<OwnedObjectPath> {
        let known = self.0.lock().unwrap();
        let found = known.items.iter().filter(|(_, item)| {
            let mut wanted = attributes.iter();
            wanted.all(|(name, value)| item.attributes.get(name) == Some(value))
        });
        found.map(|(&number, _)| item_path(number)).collect()
    }
}

fn path(path: &'static str) -> OwnedObjectPath {
    ObjectPath::from_static_str_unchecked(path).into()
}

fn item_path(number: usize) -> OwnedObjectPath {
    OwnedObjectPath::try_from(format!("{COLLECTION}/{number}")).unwrap()
}

struct Service(Keyring);

#[interface(name = "org.freedesktop.Secret.Service")]
impl Service {
    /// Only knows the way without encryption, which apps have to fall back to.
    fn open_session(
        &self,
        algorithm: &str,
        _input: Value<'_>,
    ) -> fdo::Result<(OwnedValue, OwnedObjectPath)> {
        if self.0.0.lock().unwrap().is_missing {
            // What a bus says.
            return Err(fdo::Error::ServiceUnknown(
                "The name is not activatable".to_owned(),
            ));
        }
        if algorithm != "plain" {
            return Err(fdo::Error::NotSupported(algorithm.to_owned()));
        }
        let output = Value::from("").try_to_owned().unwrap();
        Ok((output, path(SESSION)))
    }

    /// Those that are unlocked, and those that are locked.
    fn search_items(&self, attributes: Attributes) -> (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) {
        let found = self.0.find(&attributes);
        if self.0.is_locked() {
            (Vec::new(), found)
        } else {
            (found, Vec::new())
        }
    }

    /// Those that already are, and how to ask the user about the others.
    fn unlock(&self, objects: Vec<OwnedObjectPath>) -> (Vec<OwnedObjectPath>, OwnedObjectPath) {
        if self.0.is_locked() {
            (Vec::new(), path(PROMPT))
        } else {
            (objects, path(NOTHING))
        }
    }

    fn read_alias(&self, name: &str) -> OwnedObjectPath {
        path(if name == "default" {
            COLLECTION
        } else {
            NOTHING
        })
    }
}

struct Collection(Keyring);

#[interface(name = "org.freedesktop.Secret.Collection")]
impl Collection {
    async fn create_item(
        &self,
        mut properties: HashMap<String, OwnedValue>,
        secret: Secret,
        replace: bool,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> fdo::Result<(OwnedObjectPath, OwnedObjectPath)> {
        self.0.check_unlocked()?;
        let attributes = properties
            .remove("org.freedesktop.Secret.Item.Attributes")
            .and_then(|attributes| Attributes::try_from(attributes).ok())
            .ok_or_else(|| fdo::Error::InvalidArgs("there are no attributes".to_owned()))?;
        let (_, _, value, _) = secret;
        let number = {
            let mut known = self.0.0.lock().unwrap();
            let same = known
                .items
                .iter_mut()
                .find(|(_, item)| replace && item.attributes == attributes);
            if let Some((&number, item)) = same {
                item.value = value;
                return Ok((item_path(number), path(NOTHING)));
            }
            known.count += 1;
            let number = known.count;
            known.items.insert(number, Item { attributes, value });
            number
        };
        server.at(item_path(number), self.0.item(number)).await?;
        Ok((item_path(number), path(NOTHING)))
    }

    #[zbus(property)]
    fn locked(&self) -> bool {
        self.0.is_locked()
    }
}

struct ItemObject {
    keyring: Keyring,
    number: usize,
}

#[interface(name = "org.freedesktop.Secret.Item")]
impl ItemObject {
    fn get_secret(&self, session: OwnedObjectPath) -> fdo::Result<(Secret,)> {
        self.keyring.check_unlocked()?;
        let known = self.keyring.0.lock().unwrap();
        let item = known.items.get(&self.number);
        let item = item.ok_or_else(|| fdo::Error::UnknownObject("it was deleted".to_owned()))?;
        let kind = "text/plain".to_owned();
        Ok(((session, Vec::new(), item.value.clone(), kind),))
    }

    fn delete(&self) -> fdo::Result<OwnedObjectPath> {
        self.keyring.check_unlocked()?;
        let mut known = self.keyring.0.lock().unwrap();
        known.items.remove(&self.number);
        Ok(path(NOTHING))
    }

    #[zbus(property)]
    fn locked(&self) -> bool {
        self.keyring.is_locked()
    }
}

struct Prompt(Keyring);

#[interface(name = "org.freedesktop.Secret.Prompt")]
impl Prompt {
    fn prompt(&self, _window: &str, #[zbus(connection)] app: &Connection) {
        self.0.0.lock().unwrap().asking = Some(app.clone());
    }
}
