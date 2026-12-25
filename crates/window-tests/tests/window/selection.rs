//! Checks how text that isn't in a field is selected and copied. The text has 9 lines that
//! are 25 tall, of which the first ones show, and the second is a link.

use std::time::Duration;

use test_compositor::{App, Board, Key, Picture};

use crate::{assert_picture, open};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

const TEXT: &str = "one two  three\nlink to press\nfour\nfive\nsix\nseven\neight\nnine\nten";

fn start() -> App {
    let mut app = open("SelectableText", 200, 200);
    app.wait_for(|picture| bar(picture) == RED);
    app
}

fn bar(picture: &Picture) -> [u8; 3] {
    picture.pixel(100, 125)
}

fn select(app: &mut App, from: (u32, u32), to: (u32, u32)) {
    app.move_mouse(from.0, from.1);
    app.press();
    app.move_mouse(to.0, to.1);
    app.release();
}

fn copied(app: &mut App) -> String {
    app.press_key(&[Key::Ctrl], Key::C);
    app.wait_for_offer(Board::Clipboard)
}

#[test]
fn selects_and_copies() {
    let mut app = start();
    app.move_mouse(100, 15);
    app.wait_for_cursor(Some("text"));
    app.move_mouse(10, 160);
    app.wait_for_cursor(Some("default"));

    // A line has a view, which isn't copied.
    select(&mut app, (1, 15), (199, 15));
    assert_eq!(app.wait_for_offer(Board::Selection), "one two  three");
    assert_eq!(copied(&mut app), "one two  three");

    // A word, then a line, and then up to where it's clicked with Shift.
    app.click(15, 65);
    app.click(15, 65);
    assert_eq!(copied(&mut app), "four");
    app.click(15, 65);
    assert_eq!(copied(&mut app), "four");
    app.click(1, 40);
    app.click_holding(Key::Shift, 1, 65);
    assert_eq!(copied(&mut app), "link to press\n");

    app.press_key(&[Key::Shift], Key::Right);
    assert_eq!(copied(&mut app), "link to press\nf");
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), TEXT);
}

#[test]
fn shows_what_is_selected() {
    let mut app = start();
    select(&mut app, (15, 15), (40, 65));
    let picture = app.wait_for(|picture| picture.pixel(6, 57) != [255; 3]);
    assert_picture("SelectedText", &picture);
    // Pressing anything else ends it.
    app.click(100, 125);
    app.wait_for(|picture| picture.pixel(150, 15) == [255; 3] && picture.pixel(60, 31) == [255; 3]);
}

#[test]
fn presses_links_only_without_selecting() {
    let mut app = start();
    select(&mut app, (15, 40), (60, 40));
    app.wait_for_offer(Board::Selection);
    // A hand isn't always steady.
    app.move_mouse(30, 40);
    app.press();
    app.move_mouse(32, 40);
    let picture = app.wait_for(|picture| picture.pixel(60, 31) == [255; 3]);
    assert_eq!(bar(&picture), RED);
    app.release();
    app.wait_for(|picture| bar(picture) == GREEN);
}

/// It takes much less.
fn wait_for_scrolling(app: &mut App) {
    app.measure(Duration::from_millis(400), 60, |_| {});
}

#[test]
fn scrolls_while_selecting() {
    let mut app = start();
    app.move_mouse(1, 40);
    app.press();
    app.move_mouse(1, 65);
    app.turn_wheel(5);
    wait_for_scrolling(&mut app);
    // The text ends above the mouse then.
    app.move_mouse(199, 90);
    app.release();
    assert_eq!(copied(&mut app), TEXT.split_once('\n').unwrap().1);

    // Moving out of the view scrolls too.
    app.turn_wheel(-5);
    wait_for_scrolling(&mut app);
    app.move_mouse(1, 15);
    app.press();
    for y in 110..130 {
        app.move_mouse(199, y);
    }
    app.release();
    assert_eq!(copied(&mut app), TEXT);
}

#[test]
fn leaves_the_keyboard_to_fields() {
    let mut app = start();
    select(&mut app, (1, 15), (199, 15));
    assert_eq!(copied(&mut app), "one two  three");
    app.click(150, 187);
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), "field");
    app.click(15, 65);
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), TEXT);
}

#[test]
fn has_a_menu() {
    let mut app = start();
    let pick = |app: &mut App, index| {
        app.right_click(20, 15);
        app.click(50, 35 + index * 28);
    };
    const COPY: u32 = 0;
    const SELECT_ALL: u32 = 1;
    app.click(15, 65);
    app.click(15, 65);
    assert_eq!(app.wait_for_offer(Board::Selection), "four");
    app.right_click(15, 65);
    app.move_mouse(60, 85);
    let mut last = None;
    app.watch(
        Duration::from_millis(300),
        60,
        |_| {},
        |picture| last = Some(picture.clone()),
    );
    assert_picture("TextMenu", &last.unwrap());
    app.click(60, 85);
    assert_eq!(app.wait_for_offer(Board::Clipboard), "four");

    // Next to it, nothing is selected any more.
    pick(&mut app, SELECT_ALL);
    pick(&mut app, COPY);
    assert_eq!(app.wait_for_offer(Board::Clipboard), TEXT);

    // Other text has none, so this closes nothing and the link is pressed.
    app.right_click(20, 160);
    app.click(40, 40);
    app.wait_for(|picture| bar(picture) == GREEN);
}
