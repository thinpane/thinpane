//! Checks what `@thinpane/file-system` does for JavaScript. Its own tests check the rest.

use std::fs;

use test_compositor::App;

use crate::{command, output};

const GREEN: [u8; 3] = [0, 255, 0];
const RED: [u8; 3] = [255, 0, 0];

#[test]
fn reads_and_writes() {
    let home = output("files");
    let _ = fs::remove_dir_all(&home);
    let mut command = command("Files");
    command
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CACHE_HOME", home.join("cache"));
    let mut app = App::launch(command, 100, 100, 1.0);
    let picture = app.wait_for(|picture| [GREEN, RED].contains(&picture.pixel(50, 50)));
    assert_eq!(picture.pixel(50, 50), GREEN);
    // The app's own folders.
    let id = "org.thinpane.window-tests";
    assert!(home.join("data").join(id).join("some notes").is_dir());
    let done = home.join("cache").join(id).join("done");
    assert_eq!(fs::read_to_string(done).unwrap(), "done");
}
