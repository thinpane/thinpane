//! Checks what `@thinpane/sqlite` does for JavaScript. Its own tests check the rest.

use std::fs;

use thinpane_testing::{App, Role::Button};

use crate::{command, output};

const GREEN: [u8; 3] = [0, 255, 0];
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

#[test]
fn keeps_databases() {
    let home = output("databases");
    let _ = fs::remove_dir_all(&home);
    // The second time, what the first one saved is still there.
    for expected in [GREEN, BLUE] {
        let mut command = command("Databases");
        command
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_CACHE_HOME", home.join("cache"));
        let mut app = App::launch(command, 100, 100, 1.0);
        let picture = app.wait_for(|picture| [GREEN, RED, BLUE].contains(&picture.pixel(50, 50)));
        assert_eq!(picture.pixel(50, 50), expected);
        assert!(app.close().success());
    }
    let folder = home.join("data/org.thinpane.window-tests/SQLite");
    assert!(folder.join("visits.db").is_file());
}

#[test]
fn provides_databases() {
    let home = output("provided-databases");
    let _ = fs::remove_dir_all(&home);
    let mut command = command("DatabaseProviders");
    command.env("XDG_DATA_HOME", &home);
    let mut app = App::launch(command, 400, 500, 1.0);
    app.wait_for_element("a.db: 0");
    app.click_on(Button.named("Add"));
    app.wait_for_element("a.db: 1");

    // It stays open, even if `onInit` is another function.
    app.click_on(Button.named("Render"));
    app.wait_for_element("Rendered 1, 1 inits");
    app.click_on(Button.named("Add"));
    app.wait_for_element("a.db: 2");
    app.click_on(Button.named("Delete"));
    let path = home.join("org.thinpane.window-tests/SQLite/a.db");
    app.wait_for_element(format!("can't delete {} while it's open", path.display()).as_str());

    app.click_on(Button.named("Other"));
    app.wait_for_element("b.db: 0");
    app.click_on(Button.named("Delete"));
    app.wait_for_element("Deleted");

    app.click_on(Button.named("None"));
    app.click_on(Button.named("Fail"));
    app.wait_for_element("Told: no tables");
    app.wait_for_element("Caught: no tables");
}
