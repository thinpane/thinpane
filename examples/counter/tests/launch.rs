//! Opens the counter in a window, clicks its buttons and checks what it shows.
#![cfg(target_os = "linux")]

use std::{path::Path, process::Command};

use thinpane_testing::{App, Role::Button};

const BUTTON: [u8; 3] = [0x1f, 0x6f, 0xeb];
const PRESSED_BUTTON: [u8; 3] = [0x0b, 0x3d, 0x91];

#[test]
fn counts_clicks() {
    let outputs = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let counter = Path::new(env!("CARGO_BIN_EXE_counter"));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    test_bundle::bundle(folder, "index.js", &counter.with_file_name("index.bundle"));
    let mut app = App::launch_in_its_size(Command::new(counter));

    app.wait_for_element("0");
    app.wait_for_element("Pressed 0 times 👋");
    let start = app.wait_for(|picture| !picture.is_blank());
    assert_eq!((start.width(), start.height()), (480, 420));
    assert_eq!(app.min_size(), (320, 320));
    assert_eq!(app.id().as_deref(), Some("org.thinpane.counter"));

    // Next to the label.
    let area = app.wait_for_element(Button.named("Add one")).area;
    let (x, y) = (area.x as u32 + 5, area.y as u32 + 8);
    assert_eq!(start.pixel(x, y), BUTTON);
    app.move_mouse(x, y);
    app.press();
    app.wait_for(|picture| picture.pixel(x, y) == PRESSED_BUTTON);
    app.release();
    app.wait_for_element("1");
    app.wait_for_element("Pressed 1 time 👋");
    let counted = app.wait_for(|picture| *picture != start && picture.pixel(x, y) == BUTTON);
    counted.save(&outputs.join("counter.png"));

    app.click_on("Reset");
    app.wait_for(|picture| *picture == start);

    assert!(app.close().success());
}
