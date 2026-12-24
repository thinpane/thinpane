//! Runs an app in development mode, with Metro next to it.
//!
//! Release builds don't have that mode, which `cargo test --release` checks.

use std::{
    fs::{self, File},
    path::Path,
    process::Command,
};

use test_compositor::App;

use crate::output;

#[cfg(debug_assertions)]
const GREEN: [u8; 3] = [0, 255, 0];
#[cfg(debug_assertions)]
const BLUE: [u8; 3] = [0, 0, 255];

/// Opens it with a file for what it prints.
fn open(printed: &Path) -> App {
    let printed = File::create(printed).unwrap();
    let mut command = Command::new("node");
    command
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["js/start.js", "crates/window-tests/app/development.js"])
        .arg(env!("CARGO_BIN_EXE_window-tests"))
        .args(["no-bundle.js", "Development"])
        .stdout(printed.try_clone().unwrap())
        .stderr(printed);
    App::launch(command, 300, 100, 1.0)
}

#[test]
#[cfg(debug_assertions)]
fn reloads_in_the_same_window() {
    let mut app = open(&output("reload.log"));
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.click(250, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    // The new app works too.
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    assert_eq!(app.opened_windows(), 1);
    assert!(app.close().success());
}

#[test]
#[cfg(debug_assertions)]
fn says_where_errors_are() {
    let printed = output("error.log");
    let mut app = open(&printed);
    app.wait_for(|picture| picture.pixel(150, 50) == BLUE);
    app.click(150, 50);
    app.wait_for(|picture| picture.pixel(150, 50) == GREEN);
    app.click(150, 50);
    app.wait_for(|picture| picture.is_blank());
    app.close();

    let printed = fs::read_to_string(printed).unwrap();
    let count = |text| printed.matches(text).count();
    assert_eq!(count("error: Error: Something is wrong\n"), 1, "{printed}");
    assert_eq!(
        count(">  7 |   throw new Error('Something is wrong');\n"),
        1,
        "{printed}"
    );
    assert_eq!(
        count("at fail (crates/window-tests/app/development.js:7:"),
        1,
        "{printed}"
    );
    // React says which components a broken one is in.
    assert_eq!(count("doesn't exist\n"), 1, "{printed}");
    assert_eq!(
        count("at Broken (crates/window-tests/app/development.js:11:"),
        2,
        "{printed}"
    );
    assert_eq!(
        count("at Development (crates/window-tests/app/development.js:"),
        1,
        "{printed}"
    );
    // Neither its own code nor the app's makes React Native complain.
    assert_eq!(count("warning: "), 0, "{printed}");
}

#[test]
#[cfg(not(debug_assertions))]
fn is_not_in_release_builds() {
    let printed = output("release.log");
    assert!(!open(&printed).wait_until_ended().success());
    let printed = fs::read_to_string(printed).unwrap();
    assert!(
        printed.contains("failed to read the bundle no-bundle.js"),
        "{printed}"
    );
}
