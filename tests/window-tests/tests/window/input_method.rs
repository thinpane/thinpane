//! Checks how input methods and keys for accents type.

use std::time::Duration;

use thinpane_testing::{App, Board, Key};

use crate::{assert_picture, clipboard::has_length, open};

const BLUE: [u8; 3] = [0, 0, 255];

/// From top to bottom, a field with several lines, one with a single line, and one for a
/// password.
fn start() -> App {
    let mut app = open("CopiedFields", 200, 240);
    app.wait_for(has_length(7));
    app.wait_for_typing(|typing| typing.is_enabled && typing.cursor != [0; 4]);
    app
}

/// All of the focused field, once it has a length.
#[track_caller]
fn copied(app: &mut App, length: u32) -> String {
    app.wait_for(has_length(length));
    app.press_key(&[Key::Ctrl], Key::A);
    app.press_key(&[Key::Ctrl], Key::C);
    app.wait_for_offer(Board::Clipboard)
}

#[test]
fn types_what_an_input_method_finished() {
    let mut app = start();
    app.compose("n", (1, 1));
    app.compose("ni", (2, 2));
    // The app hears of it once it's finished.
    app.commit("你");
    assert_eq!(copied(&mut app, 8), "one two你");
    // It replaces what's selected, and that comes back if it's cancelled.
    app.compose("h", (1, 1));
    app.compose("", (0, 0));
    app.press_key(&[], Key::End);
    app.press_key(&[Key::Shift], Key::Left);
    app.compose("h", (1, 1));
    app.commit("好👋");
    assert_eq!(copied(&mut app, 10), "one two好👋");
    // As one change.
    app.press_key(&[Key::Ctrl], Key::Z);
    assert_eq!(copied(&mut app, 8), "one two你");
}

#[test]
fn shows_what_is_not_finished() {
    let mut app = open("GrowingField", 200, 150);
    app.wait_for(|picture| picture.pixel(5, 30) == BLUE);
    app.wait_for_typing(|typing| typing.is_enabled);
    app.press_key(&[], Key::A);
    app.wait_for(|picture| picture.pixel(35, 30) == BLUE);
    // Its second part is selected, and it needs two lines.
    app.compose("abcdefghij klmnopqrstu", (11, 22));
    let picture = app.wait_for(|picture| picture.pixel(35, 55) == BLUE);
    assert_picture("Composition", &picture);
    app.compose("", (0, 0));
    app.wait_for(|picture| picture.pixel(35, 30) == BLUE);
}

#[test]
fn says_where_the_cursor_is() {
    let mut app = start();
    let first = app.wait_for_typing(|typing| typing.cursor[0] > 0);
    assert!(!first.is_password);
    assert!(first.cursor[1] < 20 && first.cursor[3] > 10, "{first:?}");
    app.compose("ab", (2, 2));
    app.wait_for_typing(|typing| typing.cursor[0] > first.cursor[0]);
    app.click(150, 60);
    app.wait_for_typing(|typing| typing.cursor[0] == 0 && (40..80).contains(&typing.cursor[1]));
    app.click(150, 100);
    app.wait_for_typing(|typing| typing.is_password && typing.cursor[1] >= 80);
    // Where nothing can be typed, there's nothing to do for it.
    app.click(150, 140);
    app.wait_for_typing(|typing| !typing.is_enabled);
}

/// Clicks where nothing can be typed.
fn leave_fields(app: &mut App) {
    app.click(150, 140);
    app.wait_for_typing(|typing| !typing.is_enabled);
}

#[test]
fn waits_for_a_clicked_field() {
    let mut app = start();
    leave_fields(&mut app);
    app.click(150, 60);
    app.commit("a");
    assert_eq!(copied(&mut app, 1), "a");
    leave_fields(&mut app);
    app.click(150, 60);
    app.compose("b", (1, 1));
    app.commit("bc");
    assert_eq!(copied(&mut app, 3), "abc");
}

#[test]
#[should_panic(expected = "no field takes what the input method types")]
fn fails_to_type_without_a_field() {
    let mut app = start();
    leave_fields(&mut app);
    app.set_timeout(Duration::from_millis(500));
    app.commit("a");
}

/// What the user saw stays, and only once.
#[test]
fn keeps_what_was_left_unfinished() {
    let mut app = start();
    let first = app.wait_for_typing(|typing| typing.is_enabled);
    app.compose("한", (3, 3));
    app.click(150, 60);
    app.wait_for(has_length(8));
    app.wait_for_typing(|typing| typing.is_enabled && typing.starts > first.starts);
    // Some input methods finish it when they have to stop.
    app.commit("한");
    app.commit("글");
    assert_eq!(copied(&mut app, 1), "글");
    app.click(150, 10);
    app.press_key(&[], Key::A);
    assert_eq!(copied(&mut app, 9), "one two한a");

    // So does it with keys, and when the window loses the keyboard.
    app.press_key(&[], Key::End);
    app.compose("b", (1, 1));
    app.press_key(&[], Key::Left);
    app.press_key(&[], Key::A);
    assert_eq!(copied(&mut app, 11), "one two한aab");
    app.press_key(&[], Key::End);
    app.compose("c", (1, 1));
    app.focus(false);
    app.wait_for(has_length(12));
    app.focus(true);
    app.wait_for_typing(|typing| typing.is_enabled);
    app.compose("d", (1, 1));
    app.commit("d");
    assert_eq!(copied(&mut app, 13), "one two한aabcd");
}

/// All characters are as wide there.
#[test]
fn hides_it_in_passwords() {
    let mut app = start();
    app.click(150, 100);
    app.press_key(&[], Key::Home);
    app.wait_for_typing(|typing| typing.is_password && typing.cursor[0] == 0);
    app.compose("i", (1, 1));
    let width = app.wait_for_typing(|typing| typing.cursor[0] > 0).cursor[0];
    app.compose("WWWWW", (5, 5));
    let end = app
        .wait_for_typing(|typing| typing.cursor[0] > width)
        .cursor[0];
    assert!((end - 5 * width).abs() <= 5, "{width}, {end}");
}

#[test]
fn types_accents() {
    let mut app = start();
    app.use_keyboard("us", "intl");
    app.press_key(&[], Key::Quote);
    app.press_key(&[], Key::E);
    // Twice, it's the accent itself.
    app.press_key(&[], Key::Quote);
    app.press_key(&[], Key::Quote);
    assert_eq!(copied(&mut app, 9), "one twoé´");
}
