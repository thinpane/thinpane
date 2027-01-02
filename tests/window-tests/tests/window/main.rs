//! Opens apps in a window and checks what they show.
#![cfg(target_os = "linux")]

mod accessibility;
mod animation;
mod clipboard;
mod clipboard_package;
mod components;
#[cfg(debug_assertions)]
mod debugger;
mod default_title_bar;
mod development;
mod direction;
mod drive;
mod dropping;
mod files;
mod find;
mod input;
mod input_method;
mod libraries;
mod list;
mod modal;
mod network;
mod notifications;
mod paste;
mod scroll;
mod secure_store;
mod selection;
mod sqlite;
mod svg;
mod system;
mod terminal;
mod text;
mod text_input;
mod title_bar;
mod touch;
mod view;
mod windows;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
    time::Duration,
};

use thinpane_testing::{
    App, Picture,
    bus::{self, Address},
};

/// How much a pixel's red, green or blue may be off, out of 255. GPUs round the
/// smooth edges of shapes differently.
const TOLERANCE: u8 = 16;

static BUNDLE: LazyLock<PathBuf> = LazyLock::new(|| {
    let bundle = output("window-tests.bundle");
    test_bundle::bundle(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "app/index.js",
        &bundle,
    );
    bundle
});

fn output(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// Opens one of the apps in `app`.
fn open(name: &str, width: i32, height: i32) -> App {
    open_scaled(name, width, height, 1.0)
}

/// Opens it on a screen with more pixels.
fn open_scaled(name: &str, width: i32, height: i32, scale: f64) -> App {
    App::launch(command(name), width, height, scale)
}

/// The command that opens it.
fn command(name: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts/fonts.conf");
    command
        .arg(&*BUNDLE)
        .arg(name)
        .env("FONTCONFIG_FILE", fonts);
    command
}

/// The same for a desktop that has this bus, and the user's own fonts.
fn command_on(bus: &Address, name: &str) -> Command {
    let mut command = command(name);
    command
        .env(bus::VARIABLE, bus.to_string())
        .env_remove("FONTCONFIG_FILE");
    command
}

/// Checks that an app looks like its pictures in `tests/screenshots`, on
/// screens with different scales.
///
/// With `UPDATE_SCREENSHOTS` set, it replaces the pictures that don't match.
#[track_caller]
fn assert_screenshot(name: &str, width: i32, height: i32) {
    assert_screenshot_when(name, width, height, |picture, _| !picture.is_blank());
}

/// Does the same once a picture meets a condition, which also gets the scale.
#[track_caller]
fn assert_screenshot_when(
    name: &str,
    width: i32,
    height: i32,
    is_ready: impl Fn(&Picture, f64) -> bool,
) {
    for (scale, suffix) in [(1.0, ""), (1.5, "@1.5x"), (2.0, "@2x")] {
        let picture =
            open_scaled(name, width, height, scale).wait_for(|picture| is_ready(picture, scale));
        assert_picture(&format!("{name}{suffix}"), &picture);
    }
}

#[track_caller]
fn assert_picture(name: &str, picture: &Picture) {
    let expected_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/screenshots")
        .join(format!("{name}.png"));
    let expected = expected_path
        .exists()
        .then(|| Picture::open(&expected_path));
    let difference = match &expected {
        Some(expected) => match picture.difference(expected, TOLERANCE) {
            Some(difference) => Some(difference),
            None => return,
        },
        None => None,
    };

    if env::var_os("UPDATE_SCREENSHOTS").is_some() {
        fs::create_dir_all(expected_path.parent().unwrap()).unwrap();
        picture.save(&expected_path);
        return;
    }
    let actual_path = output(&format!("{name}.png"));
    picture.save(&actual_path);
    let Some(difference) = difference else {
        panic!(
            "{name} has no screenshot to compare with. If {} is right, run the tests again with \
             UPDATE_SCREENSHOTS=1.",
            actual_path.display()
        );
    };
    let difference_path = output(&format!("{name}.difference.png"));
    difference.save(&difference_path);
    panic!(
        "{name} looks different.\n  expected: {}\n  actual: {}\n  difference: {}\nIf it's right, \
         run the tests again with UPDATE_SCREENSHOTS=1.",
        expected_path.display(),
        actual_path.display(),
        difference_path.display()
    );
}

/// Runs the app for a time, in milliseconds.
fn wait(app: &mut App, duration: u64) {
    app.watch(Duration::from_millis(duration), 60, |_| {}, |_| {});
}
