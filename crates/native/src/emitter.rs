use std::{
    marker::PhantomData,
    sync::{Arc, Mutex},
};

use serde::Serialize;

use crate::{Error, serialize, value::Value};

/// Sends an event of a module to JavaScript, from any thread. Clones send the same one.
///
/// ```
/// use std::{thread, time::Duration};
/// use thinpane_native::{Emitter, Module};
///
/// fn clock() -> Module {
///     let ticks = Emitter::new();
///     let module = Module::new("Clock").event("onTick", &ticks);
///     thread::spawn(move || {
///         let mut seconds = 0;
///         // Until the app ends.
///         while ticks.emit(seconds).is_ok() {
///             thread::sleep(Duration::from_secs(1));
///             seconds += 1;
///         }
///     });
///     module
/// }
/// ```
///
/// JavaScript listens to it like this, and stops with `subscription.remove()`:
///
/// ```js
/// const subscription = Clock.onTick(seconds => console.log(seconds));
/// ```
pub struct Emitter<T> {
    event: Arc<Event>,
    value: PhantomData<fn(T)>,
}

impl<T: Serialize> Emitter<T> {
    pub fn new() -> Self {
        Self {
            event: Arc::default(),
            value: PhantomData,
        }
    }

    /// Doesn't wait for JavaScript, which gets the values in this order. If nothing
    /// listens, the value is gone. Fails once the app has ended or reloads, and if
    /// JavaScript can't have the value.
    pub fn emit(&self, value: T) -> Result<(), Error> {
        let value = value.serialize(serialize::Serializer)?;
        match &*self.event.0.lock().unwrap() {
            Listeners::None => {}
            Listeners::Some(send) => send(value),
            Listeners::Ended => return Err("the app has ended".into()),
        }
        Ok(())
    }
}

impl<T: Serialize> Default for Emitter<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for Emitter<T> {
    fn clone(&self) -> Self {
        Self {
            event: Arc::clone(&self.event),
            value: PhantomData,
        }
    }
}

impl<T> Emitter<T> {
    pub(crate) fn event(&self) -> Arc<Event> {
        Arc::clone(&self.event)
    }
}

/// Where the values of an emitter go.
#[derive(Default)]
pub struct Event(Mutex<Listeners>);

type Send = Box<dyn Fn(Value) + std::marker::Send>;

#[derive(Default)]
enum Listeners {
    /// JavaScript hasn't looked for the module yet.
    #[default]
    None,
    Some(Send),
    Ended,
}

impl Event {
    /// Has it send values from now on, unless it has ended.
    pub fn connect(&self, send: Send) {
        let mut listeners = self.0.lock().unwrap();
        if !matches!(*listeners, Listeners::Ended) {
            *listeners = Listeners::Some(send);
        }
    }

    /// Nothing is sent anymore when this returns.
    pub fn end(&self) {
        *self.0.lock().unwrap() = Listeners::Ended;
    }
}
