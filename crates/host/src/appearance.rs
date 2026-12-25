//! Follows what the user chose in the desktop's settings, like dark mode.

use std::{sync::mpsc::channel, time::Duration};

use mundy::{Contrast, Interest, ReducedMotion, Subscription};
use runtime::{ColorScheme, Preferences};
use winit::{event_loop::EventLoopProxy, window::Theme};

use crate::delegate::Wake;

/// How long the window waits to know them. They're known in a few milliseconds,
/// unless the desktop is still starting, and the app follows them later as well.
const TIMEOUT: Duration = Duration::from_millis(200);

/// Returns the preferences, and wakes the main thread when they change for as long as the
/// subscription is kept. It has to be called on the main thread.
pub fn follow_preferences(proxy: EventLoopProxy<Wake>) -> (Preferences, Subscription) {
    let (sender, first) = channel();
    let interest = Interest::ColorScheme | Interest::Contrast | Interest::ReducedMotion;
    let subscription = mundy::Preferences::subscribe(interest, move |preferences| {
        let preferences = Preferences {
            color_scheme: match preferences.color_scheme {
                mundy::ColorScheme::Dark => ColorScheme::Dark,
                mundy::ColorScheme::Light | mundy::ColorScheme::NoPreference => ColorScheme::Light,
            },
            reduced_motion: preferences.reduced_motion == ReducedMotion::Reduce,
            high_contrast: preferences.contrast == Contrast::More,
        };
        // Only the first is waited for. Telling the app twice changes nothing.
        let _ = sender.send(preferences);
        let _ = proxy.send_event(Wake::Preferences(preferences));
    });
    let preferences = first.recv_timeout(TIMEOUT).unwrap_or(Preferences {
        color_scheme: ColorScheme::Light,
        reduced_motion: false,
        high_contrast: false,
    });
    (preferences, subscription)
}

/// What the title bar looks like, or none if the system decides that itself.
pub fn theme(system: ColorScheme, chosen: Option<ColorScheme>) -> Option<Theme> {
    let color_scheme = chosen.or(cfg!(target_os = "linux").then_some(system))?;
    Some(match color_scheme {
        ColorScheme::Dark => Theme::Dark,
        _ => Theme::Light,
    })
}
