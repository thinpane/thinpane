//! Follows what the user chose in the desktop's settings, like dark mode.

use std::{sync::mpsc::channel, time::Duration};

use mundy::{AccentColor, Contrast, Interest, ReducedMotion, Subscription};
use peniko::Color;
use runtime::{ColorScheme, Preferences};
use winit::{event_loop::EventLoopProxy, window::Theme};

use crate::{Background, delegate::Wake};

/// How long the window waits to know them. They're known in a few milliseconds,
/// unless the desktop is still starting, and the app follows them later as well.
const TIMEOUT: Duration = Duration::from_millis(200);

/// What our own controls have, for desktops without such a setting.
const ACCENT_COLOR: u32 = 0xff1c_71d8;

/// Returns the preferences, and wakes the main thread when they change for as long as the
/// subscription is kept. It has to be called on the main thread.
pub fn follow_preferences(proxy: EventLoopProxy<Wake>) -> (Preferences, Subscription) {
    let (sender, first) = channel();
    let interest = Interest::ColorScheme
        | Interest::Contrast
        | Interest::ReducedMotion
        | Interest::AccentColor;
    let subscription = mundy::Preferences::subscribe(interest, move |preferences| {
        let accent_color = accent_color(preferences.accent_color);
        let preferences = Preferences {
            color_scheme: match preferences.color_scheme {
                mundy::ColorScheme::Dark => ColorScheme::Dark,
                mundy::ColorScheme::Light | mundy::ColorScheme::NoPreference => ColorScheme::Light,
            },
            reduced_motion: preferences.reduced_motion == ReducedMotion::Reduce,
            high_contrast: preferences.contrast == Contrast::More,
            accent_color,
            accent_text_color: text_color(accent_color),
        };
        // Only the first is waited for. Telling the app twice changes nothing.
        let _ = sender.send(preferences);
        let _ = proxy.send_event(Wake::Preferences(preferences));
    });
    let preferences = first.recv_timeout(TIMEOUT).unwrap_or(Preferences {
        color_scheme: ColorScheme::Light,
        reduced_motion: false,
        high_contrast: false,
        accent_color: ACCENT_COLOR,
        accent_text_color: text_color(ACCENT_COLOR),
    });
    (preferences, subscription)
}

fn accent_color(AccentColor(chosen): AccentColor) -> u32 {
    chosen.map_or(ACCENT_COLOR, |color| {
        let [red, green, blue, _] = color.to_u8_array();
        u32::from_be_bytes([0xff, red, green, blue])
    })
}

/// Black or white, whichever is easier to read on a color. That's how WCAG defines contrast.
fn text_color(background: u32) -> u32 {
    let [_, red, green, blue] = background.to_be_bytes().map(|value| {
        let value = f32::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    let luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let on_white = 1.05 / (luminance + 0.05);
    let on_black = (luminance + 0.05) / 0.05;
    if on_white >= on_black {
        0xffff_ffff
    } else {
        0xff00_0000
    }
}

/// What the title bar looks like, or none if the system decides that itself.
pub fn theme(system: ColorScheme, chosen: Option<ColorScheme>) -> Option<Theme> {
    let color_scheme = chosen.or(cfg!(target_os = "linux").then_some(system))?;
    Some(match color_scheme {
        ColorScheme::Dark => Theme::Dark,
        _ => Theme::Light,
    })
}

/// What's behind the app.
pub fn background(Background { light, dark }: Background, color_scheme: ColorScheme) -> Color {
    let color = match color_scheme {
        ColorScheme::Dark => dark,
        _ => light,
    };
    let [_, red, green, blue] = color.to_be_bytes();
    Color::from_rgb8(red, green, blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_readable_on_accents() {
        const WHITE: u32 = 0xffff_ffff;
        const BLACK: u32 = 0xff00_0000;
        for (accent, text) in [
            (ACCENT_COLOR, WHITE),
            (0xff91_41ac, WHITE),
            (0xffc8_8800, BLACK),
            (0xffff_ff00, BLACK),
            (0xff00_0000, WHITE),
        ] {
            assert_eq!(text_color(accent), text, "{accent:x}");
        }
    }
}
