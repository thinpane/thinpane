//! Checks how views scroll.

use crate::{assert_picture, open};

const RED: [u8; 3] = [255, 0, 0];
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
