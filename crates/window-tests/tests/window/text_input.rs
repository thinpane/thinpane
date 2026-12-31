//! Checks how `TextInput`s look, and what the keyboard and the mouse do in them.

use std::time::Duration;

use thinpane_testing::{App, Key, Picture};

use crate::{assert_picture, assert_screenshot, open};

const WHITE: [u8; 3] = [255, 255, 255];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];

/// How far a color goes to the right from the left edge.
fn length(picture: &Picture, y: u32, color: [u8; 3]) -> u32 {
    let is_other = |x: &u32| picture.pixel(*x, y) != color;
    (0..picture.width())
        .find(is_other)
        .unwrap_or(picture.width())
}

/// Whether there's a letter at the start of the first 25 rows.
fn has_text(picture: &Picture) -> bool {
    (0..25).any(|y| (0..12).any(|x| picture.pixel(x, y)[0] < 128))
}

fn type_keys(app: &mut App, keys: &[Key]) {
    for key in keys {
        app.press_key(&[], *key);
    }
}

#[test]
fn text_inputs() {
    assert_screenshot("TextInputs", 200, 412);
}

/// The first takes no digits, the second makes letters large, the third has two at most,
/// and the last can't be edited.
#[test]
fn respects_what_the_app_does_with_the_text() {
    let mut app = open("ChangedFields", 200, 120);
    app.wait_for(|picture| picture.pixel(175, 15) == RED);
    for y in [15, 45, 75] {
        app.click(140, y);
        type_keys(&mut app, &[Key::A, Key::One, Key::B]);
        if y == 45 {
            type_keys(&mut app, &[Key::Left, Key::Backspace]);
        } else if y == 75 {
            // There's no space left for the letter.
            type_keys(&mut app, &[Key::Backspace, Key::B, Key::One]);
        }
        app.wait_for(|picture| picture.pixel(175, y) == GREEN);
    }
    app.click(140, 105);
    type_keys(&mut app, &[Key::A]);
    let picture = app.wait_for(|picture| picture.pixel(175, 105) == GREEN);
    assert_eq!(picture.pixel(175, 75), GREEN);
}

#[test]
fn tells_the_app_what_happens() {
    let mut app = open("FieldEvents", 200, 100);
    app.wait_for(|picture| length(picture, 75, GREEN) == 20);
    type_keys(&mut app, &[Key::A, Key::B]);
    app.press_key(&[Key::Shift], Key::Left);
    type_keys(&mut app, &[Key::Backspace, Key::Enter]);
    app.wait_for(|picture| length(picture, 75, GREEN) == 160);
    // Nothing has the focus any more.
    type_keys(&mut app, &[Key::A]);
    app.press_key(&[Key::Ctrl], Key::A);
    let picture = app.wait_for(|picture| length(picture, 75, GREEN) == 160);
    assert_eq!(picture.pixel(165, 75), WHITE);
}

/// The text is about 120 wide.
#[test]
fn selects_with_the_mouse() {
    let starts = |app: &mut App| {
        app.wait_for(|picture| picture.pixel(50, 75) == RED);
        app.move_mouse(50, 25);
        app.wait_for_cursor(Some("text"));
    };
    let is_right = |picture: &Picture| picture.pixel(50, 75) == GREEN;

    // Two clicks select a word.
    let mut app = open("ReplacedWord", 200, 100);
    starts(&mut app);
    app.click(60, 25);
    app.click(60, 25);
    app.wait_for(|picture| picture.pixel(60, 10) != YELLOW);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(is_right);

    // Three select the line.
    let mut app = open("ReplacedLine", 200, 100);
    starts(&mut app);
    for _ in 0..3 {
        app.click(60, 25);
    }
    type_keys(&mut app, &[Key::A]);
    app.wait_for(is_right);

    // So does moving over it, also from the right and out of the field.
    let mut app = open("ReplacedLine", 200, 100);
    starts(&mut app);
    app.move_mouse(190, 25);
    app.press();
    app.move_mouse(100, 25);
    app.move_mouse(1, 90);
    app.release();
    app.move_mouse(100, 25);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(is_right);

    // And clicking while Shift is held.
    let mut app = open("ReplacedLine", 200, 100);
    starts(&mut app);
    app.click(1, 25);
    app.press_key(&[Key::Shift], Key::End);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(is_right);

    let mut app = open("SelectedField", 200, 100);
    starts(&mut app);
    app.click(60, 25);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(is_right);
}

#[test]
fn edits_passwords() {
    let mut app = open("PasswordField", 200, 100);
    app.wait_for(|picture| picture.pixel(50, 75) == RED);
    app.click(190, 25);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(|picture| picture.pixel(50, 75) == GREEN);
}

#[test]
fn shows_the_cursor_and_the_selection() {
    let mut app = open("GrowingField", 200, 150);
    let has_cursor = |picture: &Picture, x: u32, y: u32| {
        (x.saturating_sub(1)..=x + 1).any(|x| picture.pixel(x, y) == RED)
    };
    app.wait_for(|picture| has_cursor(picture, 0, 12));
    // It blinks.
    app.wait_for(|picture| !has_cursor(picture, 0, 12));
    app.wait_for(|picture| has_cursor(picture, 0, 12));
    // Not without the keyboard.
    app.focus(false);
    app.wait_for(|picture| !has_cursor(picture, 0, 12));
    app.focus(true);
    app.wait_for(|picture| has_cursor(picture, 0, 12));

    type_keys(&mut app, &[Key::A, Key::Enter, Key::B, Key::B]);
    app.press_key(&[Key::Shift], Key::Up);
    app.press_key(&[Key::Shift], Key::Home);
    let picture =
        app.wait_for(|picture| length(picture, 60, BLUE) == 100 && picture.pixel(2, 2) != WHITE);
    assert_picture("Selection", &picture);
}

#[test]
fn stays_scrolled_when_clicked() {
    let mut app = open("Scrollbars", 460, 240);
    // The cursor is at the end, which isn't shown.
    app.wait_for(|picture| picture.pixel(50, 40) == RED);
    app.move_mouse(425, 100);
    app.turn_wheel(4);
    let mut look = |act: &dyn Fn(&mut App)| {
        act(&mut app);
        let mut lines = Vec::new();
        let duration = Duration::from_millis(400);
        app.watch(
            duration,
            60,
            |_| {},
            |picture| {
                lines = (20..220).map(|y| picture.pixel(355, y)).collect();
            },
        );
        lines
    };
    let before = look(&|_| {});
    assert_eq!(look(&|app| app.click(425, 100)), before);
}

#[test]
fn grows_and_scrolls() {
    let mut app = open("GrowingField", 200, 150);
    app.wait_for(|picture| picture.pixel(5, 30) == BLUE);
    type_keys(&mut app, &[Key::A, Key::Enter, Key::Enter]);
    app.wait_for(|picture| picture.pixel(5, 80) == BLUE && picture.pixel(5, 70) == WHITE);
    type_keys(&mut app, &[Key::Enter; 4]);
    // It doesn't get any larger, but scrolls to the cursor.
    let picture = app.wait_for(|picture| length(picture, 110, BLUE) == 160 && !has_text(picture));
    assert_eq!(picture.pixel(5, 95), WHITE);
    // With the wheel too, and typing goes back.
    app.move_mouse(100, 50);
    app.turn_wheel(-5);
    app.wait_for(has_text);
    type_keys(&mut app, &[Key::Backspace]);
    app.wait_for(|picture| !has_text(picture));
    // Ctrl+Home goes to the start.
    app.press_key(&[Key::Ctrl], Key::Home);
    app.wait_for(has_text);
}

#[test]
fn submits_with_enter() {
    let mut app = open("SubmittingField", 200, 150);
    app.wait_for(|picture| picture.pixel(5, 30) == BLUE);
    app.press_key(&[Key::Shift], Key::Enter);
    app.wait_for(|picture| length(picture, 60, BLUE) == 40);
    type_keys(&mut app, &[Key::Enter]);
    app.wait_for(|picture| length(picture, 60, GREEN) == 40);
    // It still has the focus.
    type_keys(&mut app, &[Key::A]);
    app.wait_for(|picture| length(picture, 60, GREEN) == 60);
}

#[test]
fn does_what_the_app_asks_for() {
    let [focus, blur, clear, select] = [70, 90, 110, 130];
    let mut app = open("ControlledField", 200, 140);
    app.wait_for(|picture| length(picture, 50, RED) == 100);
    // Those can be pressed without taking the focus, because it comes after that.
    app.click(150, focus);
    app.wait_for(|picture| length(picture, 50, GREEN) == 100);
    // The cursor is at the end.
    type_keys(&mut app, &[Key::A]);
    app.wait_for(|picture| length(picture, 50, GREEN) == 120);
    app.click(150, select);
    app.wait_for(|picture| length(picture, 50, RED) == 120);
    app.click(150, focus);
    app.wait_for(|picture| length(picture, 50, GREEN) == 120);
    type_keys(&mut app, &[Key::Delete]);
    app.wait_for(|picture| length(picture, 50, GREEN) == 80);
    app.click(150, clear);
    app.wait_for(|picture| length(picture, 50, RED) == 20);
    app.click(150, focus);
    app.wait_for(|picture| length(picture, 50, GREEN) == 20);
    app.click(150, blur);
    app.wait_for(|picture| length(picture, 50, RED) == 20);
}

#[test]
fn keeps_plain_keys_from_shortcuts() {
    let mut app = open("FieldWithShortcuts", 300, 100);
    app.wait_for(|picture| length(picture, 75, RED) == 20);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(|picture| length(picture, 75, GREEN) == 20);
    app.press_key(&[Key::Ctrl], Key::K);
    app.wait_for(|picture| length(picture, 75, GREEN) == 40);
    type_keys(&mut app, &[Key::Escape]);
    app.wait_for(|picture| length(picture, 75, GREEN) == 80);
}

/// The rows of the menu are 25 tall, and the bar is 20 longer for each letter up to the "b".
#[test]
fn gives_keys_to_shortcuts_that_ask() {
    let mut app = open("FieldWithMenu", 200, 200);
    let is_picked =
        |row: u32| move |picture: &Picture| picture.pixel(100, 100 + row * 25 + 12) == GREEN;
    app.wait_for(is_picked(0));
    type_keys(&mut app, &[Key::A, Key::A, Key::Left]);
    app.press_key(&[], Key::Down);
    app.wait_for(is_picked(1));
    // It would have moved the cursor to the end.
    type_keys(&mut app, &[Key::B]);
    app.wait_for(|picture| length(picture, 75, BLUE) == 40);
    app.hold_key(&[], Key::Down);
    app.wait_for(is_picked(3));

    // The shortcut is without Shift, so this selects up to the end.
    app.press_key(&[Key::Shift], Key::Down);
    type_keys(&mut app, &[Key::B]);
    // The menu closes, and the held key doesn't go on to submit the text.
    app.hold_key(&[], Key::Enter);
    let picture = app.wait_for(|picture| picture.pixel(100, 187) == [255; 3]);
    assert_eq!(length(&picture, 75, BLUE), 40);
    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| length(picture, 75, RED) == 40);
}

/// The first line is always there, also before the field has space for the new ones.
#[test]
fn grows_without_jumping() {
    let mut app = open("GrowingField", 200, 150);
    app.wait_for(|picture| picture.pixel(5, 30) == BLUE);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(|picture| length(picture, 30, BLUE) == 40);
    let mut frame = 0;
    app.watch(
        Duration::from_millis(500),
        60,
        |app| {
            if frame % 10 == 0 && frame < 30 {
                app.press_key(&[], Key::Enter);
            }
            frame += 1;
        },
        |picture| assert!(has_text(picture)),
    );
    app.wait_for(|picture| picture.pixel(5, 105) == BLUE);
}

/// The bar under the field is as long as its text, and lower with larger letters.
#[test]
fn styles_parts_of_the_text() {
    let mut app = open("Mentions", 200, 100);
    let is_bar = |picture: &Picture, y: u32, length: u32| {
        picture.pixel(length * 10 - 1, y) == RED && picture.pixel(length * 10, y) != RED
    };
    app.wait_for(|picture| is_bar(picture, 45, 7));
    app.press_key(&[Key::Shift], Key::Left);
    app.press_key(&[Key::Shift], Key::Left);
    app.press_key(&[Key::Shift], Key::Left);
    // The selection covers the background of the last letter that's blue.
    let is_yellow = |picture: &Picture, x: u32| picture.pixel(x, 2) == YELLOW;
    let picture = app.wait_for(|picture| is_yellow(picture, 50) && !is_yellow(picture, 73));
    assert_picture("Mentions", &picture);

    // Without the mention, the field gets smaller.
    app.press_key(&[Key::Ctrl], Key::A);
    type_keys(&mut app, &[Key::A]);
    app.wait_for(|picture| is_bar(picture, 25, 1) && !is_yellow(picture, 50));
}
