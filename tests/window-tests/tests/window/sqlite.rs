//! Checks what `@thinpane/sqlite` does for JavaScript. Its own tests check the rest.

use std::fs;

use thinpane_testing::App;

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
