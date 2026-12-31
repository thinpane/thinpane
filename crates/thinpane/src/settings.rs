//! Follows the settings of Linux desktops.

use std::time::Duration;

use zbus::{
    blocking::{Connection, Proxy, connection::Builder},
    zvariant::{OwnedValue, Value},
};

/// How long the desktop has to answer once.
const TIMEOUT: Duration = Duration::from_millis(500);

/// Calls the function with a setting now, and then whenever it changes for as long as the
/// desktop runs. It has a group and a name. Fails if the desktop doesn't have it.
pub fn watch(setting: (&str, &str), on_value: impl Fn(&Value)) -> zbus::Result<()> {
    let settings = Proxy::new(
        &Connection::session()?,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    let (group, name) = setting;
    // Before reading it, so that no change is missed.
    let changes = settings.receive_signal_with_args("SettingChanged", &[(0, group), (1, name)])?;
    let now: OwnedValue = settings.call("ReadOne", &setting)?;
    on_value(&now);
    for change in changes {
        let body = change.body();
        let (_, _, value): (&str, &str, Value) = body.deserialize()?;
        on_value(&value);
    }
    Ok(())
}

/// Whether the middle mouse button pastes. GNOME has a setting for it, and other desktops
/// always do.
pub fn pastes_selection() -> bool {
    let read = || -> zbus::Result<bool> {
        let bus = Builder::session()?.method_timeout(TIMEOUT).build()?;
        let reply = bus.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadOne",
            &("org.gnome.desktop.interface", "gtk-enable-primary-paste"),
        )?;
        let value: OwnedValue = reply.body().deserialize()?;
        Ok(bool::try_from(value)?)
    };
    read().unwrap_or(true)
}
