//! Which buttons our title bar has.

use winit::event_loop::EventLoopProxy;

use crate::delegate::Wake;

/// One that windows have in their title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// Those on both sides, from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Buttons {
    pub left: Side,
    pub right: Side,
}

/// Each button is there once at most, and what's empty comes last.
type Side = [Option<Button>; 3];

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

/// Elsewhere, there's always a title bar of the system.
#[cfg(not(target_os = "linux"))]
pub fn follow(_: EventLoopProxy<Wake>) -> impl FnOnce() -> Buttons {
    Buttons::default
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
