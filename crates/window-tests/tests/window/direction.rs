//! Checks apps for languages that are written from right to left.

use std::{fs, path::Path, process::Command, thread, time::Duration};

use thinpane_testing::{App, Key, Picture};

use crate::{BUNDLE, TOLERANCE, assert_picture, output};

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

const WIDTH: u32 = 240;

/// An app that does the same as another, which it should look like in a mirror.
struct Scrolled {
    app: App,
    is_mirrored: bool,
    /// What it looked like after each step.
    pictures: Vec<(&'static str, Picture)>,
}

impl Scrolled {
    /// Does something, given where the side `x` in the usual app is in this one, and which
    /// way things go there.
    fn step(&mut self, what: &'static str, x: u32, act: impl Fn(&mut App, u32, f64)) {
        if self.is_mirrored {
            act(&mut self.app, WIDTH - 1 - x, -1.0);
        } else {
            act(&mut self.app, x, 1.0);
        }
        // Long enough for nothing to move any more.
        let mut last = None;
        self.app.watch(
            Duration::from_millis(800),
            60,
            |_| {},
            |picture| last = Some(picture.clone()),
        );
        self.pictures.push((what, last.unwrap()));
    }
}

fn scroll(language: &str, is_mirrored: bool) -> Vec<(&'static str, Picture)> {
    let settings = output("scrolls_mirrored_apps");
    let size = (WIDTH as i32, WIDTH as i32);
    let mut app = open("ScrollingViews", language, &settings, size);
    app.wait_for(|picture| !picture.is_blank());
    let mut app = Scrolled {
        app,
        is_mirrored,
        pictures: Vec::new(),
    };
    let swipe = |y, distance| {
        move |app: &mut App, x, way| {
            app.move_mouse(x, y);
            app.swipe(distance * way, 0.0);
        }
    };
    let press = |app: &mut App, x, _| app.click(x, 220);
    app.step("opening", 50, |_, _, _| {});
    app.step("scrolling", 50, swipe(30, 95.0));
    app.step("turning a page", 50, swipe(120, 130.0));
    app.step("scrolling both ways", 50, |app, x, way| {
        app.move_mouse(x, 170);
        app.swipe(50.0 * way, 30.0);
    });
    app.step("dragging a scrollbar", 223, |app, x, _| {
        app.move_mouse(x, 160);
        app.press();
        app.move_mouse(x, 180);
        app.release();
    });
    app.step("adding an item", 50, press);
    app.step("scrolling to an item", 50, press);
    app.step("scrolling to an offset", 50, press);
    app.step("scrolling to the end", 50, press);
    app.step("pressing Home", 50, |app, _, _| {
        app.press_key(&[], Key::Home);
    });
    app.step("pressing Page Down", 50, |app, _, _| {
        app.press_key(&[], Key::PageDown);
    });
    app.pictures
}

fn same(picture: &Picture, other: impl Fn(u32, u32) -> [u8; 3]) -> bool {
    (0..WIDTH).all(|x| {
        (0..WIDTH).all(|y| {
            let channels = picture.pixel(x, y).into_iter().zip(other(x, y));
            channels
                .into_iter()
                .all(|(a, b)| a.abs_diff(b) <= TOLERANCE)
        })
    })
}

#[test]
fn scrolls_mirrored_apps() {
    let mirrored = thread::spawn(|| scroll("ar_EG", true));
    let usual = scroll("en_US", false);
    let mirrored = mirrored.join().unwrap();
    let mut before: Option<&Picture> = None;
    for ((what, picture), (_, mirrored)) in usual.iter().zip(&mirrored) {
        let is_mirrored = same(picture, |x, y| mirrored.pixel(WIDTH - 1 - x, y));
        let is_new = before.is_none_or(|before| !same(picture, |x, y| before.pixel(x, y)));
        if !is_mirrored || !is_new {
            picture.save(&output("Mirror.png"));
            mirrored.save(&output("Mirror-mirrored.png"));
        }
        assert!(is_mirrored, "it isn't mirrored after {what}");
        assert!(is_new, "nothing changed after {what}");
        before = Some(picture);
    }
}

#[test]
fn mirrors_the_menu() {
    let settings = output("mirrors_the_menu");
    // Without translations, as the font has no letters for them.
    let mut app = open("AlignedTexts", "ur_PK", &settings, (260, 330));
    app.wait_for(|picture| !picture.is_blank());
    app.right_click(240, 185);
    let picture = app.wait_for(|picture| picture.pixel(150, 200) == [255; 3]);
    assert_picture("MirroredMenu", &picture);
}
