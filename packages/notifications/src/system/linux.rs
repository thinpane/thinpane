//! Asks the program of the desktop that shows notifications.

mod activation;

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
    thread,
};

use thinpane_native::{Error, app_id, app_name};
use zbus::{
    blocking::{Connection, Proxy, proxy::SignalIterator},
    zvariant::Value,
};

use crate::{Button, Notification, Responses, Urgency};

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// The action of a click that isn't on a button. Those of buttons are their indexes.
const CLICK: &str = "default";

pub const IS_SUPPORTED: bool = true;

/// Stays when the app reloads, like the notifications.
static STATE: Mutex<State> = Mutex::new(State {
    desktop: None,
    shown: Vec::new(),
    responses: None,
});

struct State {
    /// Once there was a notification.
    desktop: Option<Desktop>,
    /// The oldest is the first.
    shown: Vec<Shown>,
    /// Those of the app since it loaded last.
    responses: Option<Responses>,
}

#[derive(Clone)]
struct Desktop {
    /// Some desktops remove the app's notifications when it disconnects.
    proxy: Proxy<'static>,
    /// Whether texts are like in HTML.
    has_markup: bool,
}

struct Shown {
    identifier: String,
    /// The desktop's.
    id: u32,
    json: String,
    buttons: Vec<Button>,
}

/// Sends what the user clicks to these from now on.
pub fn tell(responses: &Responses) {
    state().responses = Some(responses.clone());
}

pub fn show(notification: Notification) -> Result<(), Error> {
    // It's kept until the desktop has answered, so that it's known when the notification is
    // closed right away.
    let mut state = state();
    let desktop = match &state.desktop {
        Some(desktop) => desktop.clone(),
        None => state.desktop.insert(connect()?).clone(),
    };

    let urgency: u8 = match notification.urgency {
        Urgency::Low => 0,
        Urgency::Normal => 1,
        Urgency::Critical => 2,
    };
    let mut hints = HashMap::from([
        ("desktop-entry", Value::from(app_id())),
        ("urgency", urgency.into()),
    ]);
    if let Some(image) = &notification.image {
        hints.insert("image-path", image.into());
    }
    match notification.sound {
        Some(true) => hints.insert("sound-name", "message-new-instant".into()),
        Some(false) => hints.insert("suppress-sound", true.into()),
        None => None,
    };
    let body = if desktop.has_markup {
        escape(&notification.body)
    } else {
        notification.body
    };
    let mut shown = state.shown.iter();
    let replaced = shown.position(|shown| shown.identifier == notification.identifier);
    let replaced_id = replaced.map_or(0, |index| state.shown[index].id);
    // The desktop has the app's own.
    let icon = "";
    let indexes: Vec<_> = (0..notification.buttons.len())
        .map(|index| index.to_string())
        .collect();
    // Desktops don't show the text of the first.
    let mut actions = vec![CLICK, ""];
    for (index, button) in indexes.iter().zip(&notification.buttons) {
        actions.extend([index, button.title.as_str()]);
    }
    let default_time = -1;
    let id: u32 = desktop
        .proxy
        .call(
            "Notify",
            &(
                app_name(),
                replaced_id,
                icon,
                &notification.title,
                body,
                actions,
                hints,
                default_time,
            ),
        )
        .map_err(|error| format!("failed to show a notification: {error}"))?;

    if let Some(index) = replaced {
        state.shown.remove(index);
    }
    state.shown.push(Shown {
        identifier: notification.identifier,
        id,
        json: notification.json,
        buttons: notification.buttons,
    });
    Ok(())
}

pub fn dismiss(identifier: &str) -> Result<(), Error> {
    close(|shown| shown.identifier == identifier)
}

pub fn dismiss_all() -> Result<(), Error> {
    close(|_| true)
}

pub fn presented() -> Vec<String> {
    let state = state();
    state.shown.iter().map(|shown| shown.json.clone()).collect()
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap()
}

fn close(is_meant: impl Fn(&Shown) -> bool) -> Result<(), Error> {
    let (desktop, closed) = {
        let mut state = state();
        let closed: Vec<_> = state
            .shown
            .extract_if(.., |shown| is_meant(shown))
            .collect();
        (state.desktop.clone(), closed)
    };
    let Some(desktop) = desktop else {
        return Ok(());
    };
    for shown in closed {
        match desktop.proxy.call("CloseNotification", &(shown.id,)) {
            // Desktops can say this when the user was faster.
            Ok(()) | Err(zbus::Error::MethodError(..)) => {}
            Err(error) => return Err(format!("failed to dismiss a notification: {error}").into()),
        }
    }
    Ok(())
}

fn connect() -> Result<Desktop, Error> {
    let connect = || {
        let proxy = Proxy::new(&Connection::session()?, SERVICE, PATH, SERVICE)?;
        let capabilities: Vec<String> = proxy.call("GetCapabilities", &())?;
        let signals = proxy.receive_all_signals()?;
        zbus::Result::Ok((proxy, capabilities, signals))
    };
    let (proxy, capabilities, signals) =
        connect().map_err(|error| format!("the desktop shows no notifications: {error}"))?;
    thread::Builder::new()
        .name("notifications".to_owned())
        .spawn(move || listen(signals))?;
    Ok(Desktop {
        proxy,
        has_markup: capabilities.iter().any(|name| name == "body-markup"),
    })
}

/// Runs until the app ends.
fn listen(signals: SignalIterator) {
    // For which notification, and what lets a window come to the front. It's sent before the click.
    let mut token: Option<(u32, String)> = None;
    for message in signals {
        let header = message.header();
        let body = message.body();
        match header.member().map(|name| name.as_str()) {
            Some("ActivationToken") => token = body.deserialize().ok(),
            Some("ActionInvoked") => {
                let token = token.take();
                if let Ok((id, action)) = body.deserialize::<(u32, String)>() {
                    let token = token.filter(|(other, _)| *other == id);
                    respond(id, &action, token.map(|(_, token)| token));
                }
            }
            Some("NotificationClosed") => {
                if let Ok((id, _reason)) = body.deserialize::<(u32, u32)>() {
                    state().shown.retain(|shown| shown.id != id);
                }
            }
            _ => {}
        }
    }
}

fn respond(id: u32, action: &str, token: Option<String>) {
    let state = state();
    // Some desktops tell all apps about all notifications.
    let Some(shown) = state.shown.iter().find(|shown| shown.id == id) else {
        return;
    };
    let button = if action == CLICK {
        None
    } else {
        let index = action.parse::<usize>().ok();
        let Some(button) = index.and_then(|index| shown.buttons.get(index)) else {
            return;
        };
        Some(button.clone())
    };
    let json = shown.json.clone();
    let responses = state.responses.clone();
    drop(state);

    let opens_app = button.as_ref().is_none_or(|button| button.opens_app);
    if opens_app && let Some(token) = token {
        activation::activate_window(token);
    }
    if let Some(responses) = responses {
        // It fails while the app reloads or ends, when nothing wants to know.
        let _ = responses.emit((json, button.map(|button| button.identifier)));
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup() {
        assert_eq!(escape("1 < 2 &amp; <b>"), "1 &lt; 2 &amp;amp; &lt;b&gt;");
    }
}
