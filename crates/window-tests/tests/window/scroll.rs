//! Checks how views scroll.

use test_compositor::Key;

use crate::{assert_picture, open};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const GRAY: [u8; 3] = [128, 128, 128];
const PURPLE: [u8; 3] = [170, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn scrolls_with_a_wheel() {
    let mut app = open("Scrolling", 460, 240);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);

    // The inner one has 110 to go, and the outer one takes the rest.
    app.move_mouse(120, 100);
    app.turn_wheel(3);
    let picture = app.wait_for(|picture| picture.pixel(120, 50) != RED);
    assert_picture("ScrolledWithWheel", &picture);

    // The inner one isn't under the mouse any more, until the outer one is back.
    app.turn_wheel(-10);
    app.wait_for(|picture| picture.pixel(120, 120) == PURPLE);
    app.turn_wheel(-10);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);
}

#[test]
fn scrolls_with_a_touchpad() {
    let mut app = open("Scrolling", 460, 240);
    app.wait_for(|picture| picture.pixel(260, 100) == RED);

    app.move_mouse(340, 100);
    // As far as it goes, which is 270.
    app.swipe(260.0, 5.0);
    app.swipe(20.0, 5.0);
    let picture = app.wait_for(|picture| picture.pixel(400, 100) == GRAY);
    assert_picture("ScrolledWithTouchpad", &picture);

    app.click(400, 100);
    app.wait_for(|picture| picture.pixel(400, 100) == WHITE);
}

#[test]
fn stays_in_place_and_scrolls_when_told() {
    let mut app = open("History", 360, 240);
    // It starts in the middle of the second row.
    let picture = app.wait_for(|picture| picture.pixel(300, 100) == BLUE);
    let before: Vec<_> = (20..220).map(|y| picture.pixel(100, y)).collect();

    app.click(300, 100);
    let picture = app.wait_for(|picture| picture.pixel(300, 100) == GREEN);
    let after: Vec<_> = (20..220).map(|y| picture.pixel(100, y)).collect();
    assert_eq!(before, after);

    app.click(300, 100);
    app.wait_for(|picture| picture.pixel(100, 30) == GRAY && picture.pixel(300, 100) == BLUE);
}

#[test]
fn scrolls_with_keys() {
    const YELLOW: [u8; 3] = [255, 255, 0];
    let mut app = open("Scrolling", 460, 240);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);
    // It's the first one until something is pressed.
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(120, 50) == YELLOW);
    app.press_key(&[], Key::Home);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);

    // First the inner one, and then the one around it.
    app.click(120, 50);
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(120, 120) == PURPLE);
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(120, 50) == YELLOW);

    app.click(340, 100);
    let picture = app.wait_for(|picture| picture.pixel(260, 100) == RED);
    let second = picture.pixel(310, 100);
    app.press_key(&[], Key::Right);
    let picture = app.wait_for(|picture| picture.pixel(260, 100) == second);
    assert_eq!(picture.pixel(120, 50), YELLOW);
    app.press_key(&[], Key::PageDown);
    app.press_key(&[], Key::PageDown);
    app.wait_for(|picture| picture.pixel(400, 100) == GRAY);
}
