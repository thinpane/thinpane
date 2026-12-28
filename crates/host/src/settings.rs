//! Follows the settings of Linux desktops.

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedValue, Value},
};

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
