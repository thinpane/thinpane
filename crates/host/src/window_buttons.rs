//! Which buttons title bars have, ours and those that apps draw themselves.

use std::{
    mem,
    sync::{Arc, Mutex},
};

use native::{Emitter, Module};
use serde::{Serialize, Serializer};
use winit::event_loop::EventLoopProxy;

use crate::delegate::Wake;

/// One that windows have in their title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// Those on both sides, from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Buttons {
    #[serde(serialize_with = "serialize_side")]
    pub left: Side,
    #[serde(serialize_with = "serialize_side")]
    pub right: Side,
}

/// Each button is there once at most, and what's empty comes last.
type Side = [Option<Button>; 3];

/// Leaves out what's empty.
fn serialize_side<S: Serializer>(side: &Side, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(side.iter().flatten())
}

impl Default for Buttons {
    /// For desktops that don't say.
    fn default() -> Self {
        Self {
            left: [None; 3],
            right: [Button::Minimize, Button::Maximize, Button::Close].map(Some),
        }
    }
}

/// Returns those that GNOME has, and wakes the main thread when that changes. Other desktops
/// don't have the setting.
#[cfg(target_os = "linux")]
pub fn follow(proxy: EventLoopProxy<Wake>) -> impl FnOnce() -> Buttons {
    use std::{sync::mpsc::channel, thread, time::Duration};

    use crate::settings;

    const SETTING: (&str, &str) = ("org.gnome.desktop.wm.preferences", "button-layout");

    /// How long the window waits for it, as for the other settings.
    const TIMEOUT: Duration = Duration::from_millis(200);

    let (sender, first) = channel();
    thread::spawn(move || {
        let _ = settings::watch(SETTING, |value| {
            if let Ok(layout) = <&str>::try_from(value) {
                let buttons = parse(layout);
                let _ = sender.send(buttons);
                let _ = proxy.send_event(Wake::WindowButtons(buttons));
            }
        });
    });
    move || first.recv_timeout(TIMEOUT).unwrap_or_default()
}

/// Elsewhere, they're always the same.
#[cfg(not(target_os = "linux"))]
pub fn follow(_: EventLoopProxy<Wake>) -> impl FnOnce() -> Buttons {
    || {
        if cfg!(target_os = "macos") {
            // The system's own are there, even in title bars that apps draw.
            Buttons {
                left: [None; 3],
                right: [None; 3],
            }
        } else {
            Buttons::default()
        }
    }
}

/// Tells an app which there are, for the title bars it draws.
pub struct Reporter {
    buttons: Arc<Mutex<Buttons>>,
    changes: Emitter<Buttons>,
}

impl Reporter {
    /// Comes with the module that the app gets them from.
    pub fn new(buttons: Buttons) -> (Self, Module) {
        let buttons = Arc::new(Mutex::new(buttons));
        let changes = Emitter::new();
        let current = Arc::clone(&buttons);
        let module = Module::new("TitleBarButtons")
            .function("get", move || Ok(*current.lock().unwrap()))
            .event("onChange", &changes);
        (Self { buttons, changes }, module)
    }

    /// Telling it the same again does nothing.
    pub fn set(&self, buttons: Buttons) {
        // Kept too, because the app may not listen yet.
        let last = mem::replace(&mut *self.buttons.lock().unwrap(), buttons);
        if buttons != last {
            // It fails only once the app has ended.
            let _ = self.changes.emit(buttons);
        }
    }
}

/// Reads a layout like `appmenu:minimize,close`.
#[cfg(target_os = "linux")]
fn parse(layout: &str) -> Buttons {
    let mut found = Vec::new();
    let mut side = |names: &str| {
        let mut side = [None; 3];
        let mut places = side.iter_mut();
        for name in names.split(',') {
            let button = match name.trim() {
                "minimize" => Button::Minimize,
                "maximize" => Button::Maximize,
                "close" => Button::Close,
                // Such as menus, which we don't have.
                _ => continue,
            };
            if !found.contains(&button)
                && let Some(place) = places.next()
            {
                found.push(button);
                *place = Some(button);
            }
        }
        side
    };
    let (left, right) = layout.split_once(':').unwrap_or((layout, ""));
    Buttons {
        left: side(left),
        right: side(right),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{Button::*, *};

    #[test]
    fn reads_layouts() {
        let none = [None; 3];
        for (layout, left, right) in [
            ("appmenu:close", none, [Some(Close), None, None]),
            (
                "close,minimize:maximize",
                [Some(Close), Some(Minimize), None],
                [Some(Maximize), None, None],
            ),
            // Without the colon, all are on the left.
            ("close", [Some(Close), None, None], none),
            (
                "close:close, spacer,minimize",
                [Some(Close), None, None],
                [Some(Minimize), None, None],
            ),
            (":", none, none),
        ] {
            assert_eq!(parse(layout), Buttons { left, right }, "{layout}");
        }
    }
}
