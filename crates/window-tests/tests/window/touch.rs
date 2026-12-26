//! Checks how views respond to fingers on a touchscreen.

use test_compositor::Picture;

use crate::open;

const WHITE: [u8; 3] = [255, 255, 255];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

fn has_presses(count: u32) -> impl Fn(&Picture) -> bool {
    move |picture| {
        let is_blue = |press: u32| picture.pixel(press * 20 + 10, 110) == BLUE;
        (0..count).all(is_blue) && !is_blue(count)
    }
}

#[test]
fn presses_with_fingers() {
    let mut app = open("TwoButtons", 200, 150);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.tap(50, 50);
    app.wait_for(has_presses(1));

    // React Native only follows one press at a time, which is the first.
    app.put_finger(0, 50, 50);
    app.put_finger(1, 150, 50);
    let picture = app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    assert_eq!(picture.pixel(150, 50), RED);
    app.lift_finger(1);
    app.lift_finger(0);
    app.wait_for(has_presses(2));
}

#[test]
fn presses_nothing_after_all() {
    let mut app = open("TwoButtons", 200, 150);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    // Lifted somewhere else.
    app.put_finger(0, 50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.move_finger(0, 50, 145);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.lift_finger(0);

    // The desktop needs the finger for something else.
    app.put_finger(0, 50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.cancel_finger(0, 55, 50);
    let picture = app.wait_for(|picture| picture.pixel(50, 50) == RED);
    assert_eq!(picture.pixel(10, 110), WHITE);

    app.tap(150, 50);
    app.wait_for(has_presses(1));
}

#[test]
fn follows_two_fingers() {
    let mut app = open("Pinched", 200, 100);
    let ends_at = |x: u32| {
        move |picture: &Picture| picture.pixel(x - 1, 10) == BLUE && picture.pixel(x, 10) == WHITE
    };
    app.wait_for(ends_at(100));
    app.put_finger(0, 50, 50);
    app.put_finger(1, 100, 50);
    app.move_finger(1, 130, 50);
    app.wait_for(ends_at(80));
    app.move_finger(0, 20, 50);
    app.wait_for(ends_at(110));
    app.lift_finger(1);
    app.move_finger(0, 30, 50);
    app.wait_for(|picture| picture.pixel(0, 10) == WHITE);
}

/// The buttons are at 50, 150 and so on. The first goes when it's pressed.
#[test]
fn hovers_nothing_after_a_tap() {
    let mut app = open("HoveredButtons", 200, 400);
    app.wait_for(|picture| picture.pixel(50, 350) == RED);
    app.tap(50, 50);
    app.wait_for(|picture| picture.pixel(50, 350) == WHITE && picture.pixel(50, 50) == RED);
    app.tap(50, 150);
    app.wait_for(|picture| picture.pixel(50, 150) == RED);
}
