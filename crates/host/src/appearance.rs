//! Follows the desktop's light or dark mode.

use std::{sync::mpsc::channel, time::Duration};

use mundy::{Interest, Preferences, Subscription};
use runtime::ColorScheme;
use winit::{event_loop::EventLoopProxy, window::Theme};

use crate::delegate::Wake;

/// How long the window waits to know the mode. It's known in a few milliseconds,
/// unless the desktop is still starting, and the app follows it later as well.
const TIMEOUT: Duration = Duration::from_millis(200);

/// Returns the mode, and wakes the main thread when it changes for as long as the
/// subscription is kept. It has to be called on the main thread.
pub fn follow_color_scheme(proxy: EventLoopProxy<Wake>) -> (ColorScheme, Subscription) {
    let (sender, first) = channel();
    let subscription = Preferences::subscribe(Interest::ColorScheme, move |preferences| {
        let color_scheme = match preferences.color_scheme {
            mundy::ColorScheme::Dark => ColorScheme::Dark,
            mundy::ColorScheme::Light | mundy::ColorScheme::NoPreference => ColorScheme::Light,
        };
        // Only the first is waited for. Telling the app twice changes nothing.
        let _ = sender.send(color_scheme);
        let _ = proxy.send_event(Wake::ColorScheme(color_scheme));
    });
    let color_scheme = first.recv_timeout(TIMEOUT).unwrap_or(ColorScheme::Light);
    (color_scheme, subscription)
}

/// What the title bar looks like, or none if the system decides that itself.
pub fn theme(system: ColorScheme, chosen: Option<ColorScheme>) -> Option<Theme> {
    let color_scheme = chosen.or(cfg!(target_os = "linux").then_some(system))?;
    Some(match color_scheme {
        ColorScheme::Dark => Theme::Dark,
        _ => Theme::Light,
    })
}
