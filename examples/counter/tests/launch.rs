//! Opens the counter in a window, clicks its buttons and checks what it shows.
#![cfg(target_os = "linux")]

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use test_compositor::{App, Picture};

const BUTTON: [u8; 3] = [0x1f, 0x6f, 0xeb];
const PRESSED_BUTTON: [u8; 3] = [0x0b, 0x3d, 0x91];

/// Bundles the counter with Metro.
fn bundle() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("counter.js");
    let output = Command::new("node")
        .current_dir(&root)
        .args(["node_modules/metro/src/cli.js", "build"])
        .args(["examples/counter/index.js", "--platform", "thinpane"])
        .args(["--config", "metro.config.js", "--out"])
        .arg(&bundle)
        .output()
        .expect("failed to run Metro");
    assert!(
        output.status.success(),
        "Metro failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    bundle
}

/// A point in each button, from left to right. They're all in one row.
fn buttons(picture: &Picture) -> Vec<(u32, u32)> {
    let is_button = |x, y| picture.pixel(x, y) == BUTTON;
    let Some(top) = (0..picture.height()).find(|&y| (0..picture.width()).any(|x| is_button(x, y)))
    else {
        return Vec::new();
    };
    (1..picture.width())
        .filter(|&x| is_button(x, top) && !is_button(x - 1, top))
        // Away from the edge, but not as far as the label.
        .map(|x| (x + 5, top + 8))
        .collect()
}

#[test]
fn counts_clicks() {
    let mut counter = Command::new(env!("CARGO_BIN_EXE_counter"));
    counter.arg(bundle());
    let mut app = App::launch(counter, 800, 600);

    let start = app.wait_for(|picture| buttons(picture).len() == 2);
    assert_eq!((start.width(), start.height()), (800, 600));
    let [add, reset] = buttons(&start)[..] else {
        unreachable!()
    };

    app.move_mouse(add.0, add.1);
    app.press();
    app.wait_for(|picture| picture.pixel(add.0, add.1) == PRESSED_BUTTON);

    // The count is above the buttons, and nothing else there changes.
    let count = |picture: &Picture| picture.top_rows(add.1 - 20).to_vec();
    let zero = count(&start);
    app.release();
    let counted =
        app.wait_for(|picture| count(picture) != zero && picture.pixel(add.0, add.1) == BUTTON);
    counted.save(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("counter.png"));

    app.move_mouse(reset.0, reset.1);
    app.press();
    app.release();
    app.wait_for(|picture| *picture == start);

    assert!(app.close().success());
}
