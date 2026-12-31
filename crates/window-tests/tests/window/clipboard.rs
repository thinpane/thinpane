//! Checks how text is copied and pasted. The app has a field with several lines at the
//! top, then one with a single line, and one for a password.

use std::time::{Duration, Instant};

use thinpane_testing::{App, Board, Key, Picture};

use crate::{assert_picture, open};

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

    // Whoever waits for the text gets an answer in the end.
    app.offer_nothing(Board::Clipboard);
    app.click(100, 180);
    app.wait_for(has_length(0));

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

/// Where an item of a menu is that opened at a point.
pub fn item(at: (u32, u32), index: u32) -> (u32, u32) {
    (at.0 + 30, at.1 + 20 + index * 28)
}

#[test]
fn has_a_menu() {
    const CUT: u32 = 0;
    const COPY: u32 = 1;
    const PASTE: u32 = 2;
    const SELECT_ALL: u32 = 3;
    let mut app = start();
    let pick = |app: &mut App, at: (u32, u32), index| {
        app.right_click(at.0, at.1);
        let (x, y) = item(at, index);
        app.click(x, y);
    };
    let first = (5, 5);
    pick(&mut app, first, SELECT_ALL);
    // It's all still selected if the menu opens there.
    pick(&mut app, first, COPY);
    assert_eq!(app.wait_for_offer(Board::Clipboard), "one two");
    pick(&mut app, first, CUT);
    app.wait_for(has_length(0));
    assert_eq!(app.wait_for_offer(Board::Clipboard), "one two");
    pick(&mut app, first, PASTE);
    app.wait_for(has_length(7));

    // The other field gets the focus. What does nothing leaves the menu open.
    let second = (20, 60);
    app.right_click(second.0, second.1);
    let (x, y) = item(second, COPY);
    app.click(x, y);
    let (x, y) = item(second, PASTE);
    app.click(x, y);
    app.wait_for(has_length(7));
    press(&mut app, &[Key::V]);
    app.wait_for(has_length(14));

    // The keyboard is for the menu while it's open.
    app.press_key(&[], Key::Menu);
    app.press_key(&[], Key::A);
    app.press_key(&[], Key::Escape);
    app.press_key(&[], Key::A);
    app.wait_for(has_length(15));
    app.press_key(&[], Key::Menu);
    app.press_key(&[], Key::End);
    app.press_key(&[], Key::Enter);
    app.press_key(&[], Key::Backspace);
    app.wait_for(has_length(0));

    // A click next to it only closes it, and isn't one on the button there.
    app.right_click(5, 60);
    app.click(195, 220);
    press(&mut app, &[Key::V]);
    let picture = app.wait_for(has_length(7));
    assert_eq!(picture.pixel(150, 220), RED);
}

#[test]
fn has_a_menu_for_fingers() {
    const PASTE: u32 = 2;
    let mut app = start();
    app.right_click(5, 5);
    let (x, y) = item((5, 5), 3);
    app.tap(x, y);
    app.press_key(&[Key::Ctrl], Key::X);
    app.wait_for(has_length(0));

    app.right_click(5, 5);
    // It's what is under the finger in the end that counts.
    app.put_finger(0, x, y);
    let (x, y) = item((5, 5), PASTE);
    app.move_finger(0, x, y);
    app.lift_finger(0);
    app.wait_for(has_length(7));

    // Next to it, a tap only closes it.
    app.right_click(5, 60);
    app.tap(195, 220);
    press(&mut app, &[Key::V, Key::V]);
    let picture = app.wait_for(has_length(14));
    assert_eq!(picture.pixel(150, 220), RED);
}

#[test]
fn draws_menus() {
    for (name, is_dark) in [("Menu", false), ("DarkMenu", true)] {
        let mut app = open(
            if is_dark {
                "DarkMenuFields"
            } else {
                "MenuFields"
            },
            240,
            160,
        );
        app.wait_for(|picture| !picture.is_blank());
        // There's no space for it on the right.
        app.press_key(&[Key::Shift], Key::Home);
        app.right_click(if is_dark { 230 } else { 10 }, 15);
        app.move_mouse(if is_dark { 200 } else { 60 }, 92);
        let mut last = None;
        app.watch(
            Duration::from_millis(300),
            60,
            |_| {},
            |picture| last = Some(picture.clone()),
        );
        assert_picture(name, &last.unwrap());
    }
}
