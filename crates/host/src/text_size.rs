//! Follows how large the user wants text.

use winit::event_loop::EventLoopProxy;

use crate::delegate::Wake;

/// Returns how much larger than usual it should be, and wakes the main thread when that
/// changes.
#[cfg(any(target_os = "linux", windows))]
pub fn follow(proxy: EventLoopProxy<Wake>) -> impl FnOnce() -> f32 {
    use std::{sync::mpsc::channel, thread, time::Duration};

    /// How long the window waits for it, as for the other settings.
    const TIMEOUT: Duration = Duration::from_millis(200);

    let (sender, first) = channel();
    thread::spawn(move || {
        // Other desktops than GNOME may not have it. Then text has its usual size.
        let _ = system::watch(|scale| {
            let _ = sender.send(scale);
            let _ = proxy.send_event(Wake::TextSize(scale));
        });
    });
    move || first.recv_timeout(TIMEOUT).unwrap_or(1.0)
}

/// Not supported yet, so text always has its usual size.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn follow(_: EventLoopProxy<Wake>) -> impl FnOnce() -> f32 {
    || 1.0
}

#[cfg(target_os = "linux")]
mod system {
    use zbus::{
        blocking::{Connection, Proxy},
        zvariant::{OwnedValue, Value},
    };

    const SETTING: (&str, &str) = ("org.gnome.desktop.interface", "text-scaling-factor");

    /// Calls the function with the size now, and then with each new one for as long as the
    /// desktop runs.
    pub fn watch(on_size: impl Fn(f32)) -> zbus::Result<()> {
        let settings = Proxy::new(
            &Connection::session()?,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )?;
        let (group, name) = SETTING;
        // Before reading it, so that no change is missed.
        let changes =
            settings.receive_signal_with_args("SettingChanged", &[(0, group), (1, name)])?;
        let now: OwnedValue = settings.call("ReadOne", &SETTING)?;
        if let Some(scale) = to_scale(&now) {
            on_size(scale);
        }
        for change in changes {
            let body = change.body();
            let (_, _, value): (&str, &str, Value) = body.deserialize()?;
            if let Some(scale) = to_scale(&value) {
                on_size(scale);
            }
        }
        Ok(())
    }

    fn to_scale(value: &Value) -> Option<f32> {
        let scale = f64::try_from(value).ok()?;
        (scale.is_finite() && scale > 0.0).then_some(scale as f32)
    }
}

#[cfg(windows)]
mod system {
    use std::sync::mpsc::channel;

    use windows::{Foundation::TypedEventHandler, UI::ViewManagement::UISettings, core::Result};

    /// Calls the function with the size now, and then with each new one.
    pub fn watch(on_size: impl Fn(f32)) -> Result<()> {
        let settings = UISettings::new()?;
        let (sender, changes) = channel();
        // Before reading it, so that no change is missed. It's called on another thread.
        settings.TextScaleFactorChanged(&TypedEventHandler::new(move |_, _| {
            let _ = sender.send(());
            Ok(())
        }))?;
        loop {
            on_size(settings.TextScaleFactor()? as f32);
            if changes.recv().is_err() {
                return Ok(());
            }
        }
    }
}
