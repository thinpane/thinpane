use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};

use test_compositor::{App, Picture};

pub const BLACK: [u8; 3] = [0, 0, 0];
pub const WHITE: [u8; 3] = [255, 255, 255];
pub const RED: [u8; 3] = [255, 0, 0];
pub const GREEN: [u8; 3] = [0, 255, 0];
pub const BLUE: [u8; 3] = [0, 0, 255];
pub const YELLOW: [u8; 3] = [255, 255, 0];

static BUNDLE: LazyLock<PathBuf> = LazyLock::new(|| {
    let bundle = output("window-tests.js");
    test_bundle::bundle("crates/window-tests/app/index.js", &bundle);
    bundle
});

fn output(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// Opens one of the apps in `app/index.js`.
pub fn open(name: &str, width: i32, height: i32) -> App {
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&*BUNDLE).arg(name);
    App::launch(command, width, height)
}

/// What an app shows once it's drawn, which is also saved as a PNG with its name.
/// All the apps cover the window, so its corner has their colour.
pub fn screenshot(name: &str, width: i32, height: i32) -> Picture {
    let picture = open(name, width, height).wait_for(|picture| picture.pixel(0, 0) == WHITE);
    picture.save(&output(&format!("{name}.png")));
    picture
}
