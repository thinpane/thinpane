//! Checks how text is copied and pasted. The app has a field with several lines at the
//! top, then one with a single line, and one for a password.

use std::time::{Duration, Instant};

use test_compositor::{App, Board, Key, Picture};

use crate::open;

const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const RED: [u8; 3] = [255, 0, 0];

/// Whether the last field that changed has a text of this length.
pub fn has_length(length: u32) -> impl Fn(&Picture) -> bool {
    move |picture| {
        let is_long = |length: u32| picture.pixel(length * 10, 140) == BLUE;
        (length == 0 || is_long(length - 1)) && !is_long(length)
    }
}

fn start() -> App {
    let mut app = open("CopiedFields", 200, 240);
    app.wait_for(has_length(7));
    app
}

fn press(app: &mut App, keys: &[Key]) {
    for key in keys {
        app.press_key(&[Key::Ctrl], *key);
    }
}

/// Copies all of the focused field.
fn copied(app: &mut App) -> String {
    press(app, &[Key::A, Key::C]);
    app.wait_for_offer(Board::Clipboard)
}

#[test]
fn copies_cuts_and_pastes() {
    let mut app = start();
    assert_eq!(copied(&mut app), "one two");
    press(&mut app, &[Key::X]);
    app.wait_for(has_length(0));
    assert_eq!(app.wait_for_offer(Board::Clipboard), "one two");
    // Its own text comes back, however soon that is.
    press(&mut app, &[Key::V]);
    app.wait_for(has_length(7));
    press(&mut app, &[Key::V]);
    app.wait_for(has_length(14));

    // From another app, with its line breaks. The other field has space for one line.
    app.offer(Board::Clipboard, "a\r\n👋\tb\u{1b}");
    press(&mut app, &[Key::A, Key::V]);
    app.wait_for(has_length(6));
    assert_eq!(copied(&mut app), "a\n👋\tb");
    app.click(150, 60);
    press(&mut app, &[Key::V]);
    app.wait_for(has_length(5));
    assert_eq!(copied(&mut app), "a👋\tb");
}

#[test]
fn keeps_passwords() {
    let mut app = start();
    app.offer(Board::Clipboard, "abc");
    app.click(150, 100);
    press(&mut app, &[Key::A, Key::C, Key::X]);
    app.press_key(&[Key::Shift], Key::Home);
    press(&mut app, &[Key::End, Key::V]);
    // It's still what the other app copied.
    app.wait_for(has_length(9));
}

#[test]
fn undoes_what_was_done() {
    let mut app = start();
    for key in [Key::Space, Key::A, Key::B] {
        app.press_key(&[], key);
    }
    app.wait_for(has_length(10));
    press(&mut app, &[Key::Z]);
    app.wait_for(has_length(8));
    press(&mut app, &[Key::Z]);
    app.wait_for(has_length(7));
    press(&mut app, &[Key::Y]);
    app.wait_for(has_length(8));
    app.press_key(&[Key::Ctrl, Key::Shift], Key::Z);
    app.wait_for(has_length(10));
    assert_eq!(copied(&mut app), "one two ab");
}

#[test]
fn pastes_with_the_middle_button() {
    let mut app = start();
    app.offer(Board::Selection, "ab");
    // The other field isn't focused before that.
    app.middle_click(150, 60);
    app.wait_for(has_length(2));
    app.click(150, 10);
    app.press_key(&[Key::Ctrl, Key::Shift], Key::Left);
    assert_eq!(app.wait_for_offer(Board::Selection), "two");
    app.middle_click(150, 60);
    app.wait_for(has_length(5));
    assert_eq!(copied(&mut app), "abtwo");
    assert_eq!(app.wait_for_offer(Board::Selection), "abtwo");

    // Selecting with the mouse is enough too.
    app.move_mouse(199, 10);
    app.press();
    app.move_mouse(0, 10);
    app.release();
    assert_eq!(app.wait_for_offer(Board::Selection), "one two");
}

/// The app that copied may never say what.
#[test]
fn keeps_running_while_another_app_hangs() {
    let mut app = start();
    app.offer_nothing(Board::Clipboard);
    let start = Instant::now();
    press(&mut app, &[Key::V]);
    app.press_key(&[], Key::A);
    app.wait_for(has_length(8));
    assert!(start.elapsed() < Duration::from_secs(1));
    // Then both ways work again.
    assert_eq!(copied(&mut app), "one twoa");
    app.offer(Board::Clipboard, "b");
    press(&mut app, &[Key::V]);
    app.wait_for(has_length(1));

    // Neither does it keep the app from closing.
    app.offer_nothing(Board::Clipboard);
    press(&mut app, &[Key::V]);
    let start = Instant::now();
    assert!(app.close().success());
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn has_the_clipboard_of_react_native() {
    let mut app = start();
    app.offer(Board::Clipboard, "abc");
    app.click(100, 180);
    app.wait_for(has_length(3));
    app.wait_for(|picture| picture.pixel(100, 220) == RED);
    app.click(100, 220);
    let picture = app.wait_for(|picture| picture.pixel(100, 220) != RED);
    assert_eq!(picture.pixel(100, 220), GREEN);
    assert_eq!(app.wait_for_offer(Board::Clipboard), "é👋");
}
