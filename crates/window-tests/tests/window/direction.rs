//! Checks apps for languages that are written from right to left.

use std::{fs, path::Path, process::Command};

use test_compositor::{App, Picture};

use crate::{BUNDLE, assert_picture, output};

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// Opens an app for a user with this language. What it chooses is kept in a folder.
fn open(app: &str, language: &str, settings: &Path, (width, height): (i32, i32)) -> App {
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts/fonts.conf");
    command
        .arg(&*BUNDLE)
        .arg(app)
        .env("FONTCONFIG_FILE", fonts)
        .env("LANGUAGE", language)
        .env("XDG_CONFIG_HOME", settings);
    App::launch(command, width, height, 1.0)
}

#[test]
fn mirrors_apps() {
    let settings = output("mirrors_apps");
    let _ = fs::remove_dir_all(&settings);
    let mut app = open("Sides", "ar_EG", &settings, (200, 200));
    let picture = app.wait_for(|picture| !picture.is_blank());
    assert_picture("Sides", &picture);
}

/// Whether what's at the left and at the start are on the right.
fn sides(picture: &Picture) -> Option<(bool, bool)> {
    let is_right = |y| match (picture.pixel(5, y), picture.pixel(195, y)) {
        (RED, _) => Some(false),
        (_, RED) => Some(true),
        _ => None,
    };
    Some((is_right(5)?, is_right(25)?))
}

#[test]
fn chooses_the_direction() {
    let open = |name: &str, language| {
        let settings = output(&format!("chooses_the_direction-{name}"));
        open("Directions", language, &settings, (200, 200))
    };
    let wait = |app: &mut App, expected| {
        app.wait_for(|picture| sides(picture) == Some(expected));
    };
    // What each button does the next time that the app starts.
    for (index, name, language, before, after) in [
        (0, "forces", "en_US", (false, false), (true, true)),
        (1, "refuses", "he_IL", (true, true), (false, false)),
        (2, "keeps", "fa_IR", (true, true), (false, true)),
    ] {
        let _ = fs::remove_dir_all(output(&format!("chooses_the_direction-{name}")));
        let mut app = open(name, language);
        wait(&mut app, before);
        let button = 50 + index * 20;
        app.click(100, button);
        let picture = app.wait_for(|picture| picture.pixel(100, button) == BLUE);
        assert_eq!(sides(&picture), Some(before));
        drop(app);
        wait(&mut open(name, language), after);
    }
}

#[test]
fn aligns_text_with_the_layout() {
    // The sides of a mirrored app are swapped, and so is the direction of each.
    for language in ["en_US", "ar_EG"] {
        let settings = output("aligns_text");
        let mut app = open("AlignedTexts", language, &settings, (260, 240));
        let picture = app.wait_for(|picture| !picture.is_blank());
        assert_picture("AlignedTexts", &picture);
    }
}
