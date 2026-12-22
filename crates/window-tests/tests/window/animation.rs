//! Checks animations that run without JavaScript.

use std::time::Duration;

use crate::open;

const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn moves_while_javascript_is_busy() {
    let mut app = open("MovingButton", 200, 100);
    app.wait_for(|picture| picture.pixel(25, 25) == RED);
    app.click(100, 75);
    app.wait_for(|picture| {
        let is_between = picture.pixel(2, 25) == WHITE && picture.pixel(198, 25) == WHITE;
        is_between && picture.pixel(100, 25) == RED
    });
    let arrived = app.wait_for(|picture| picture.pixel(198, 25) == RED);
    assert_eq!(arrived.pixel(100, 75), BLACK);
    app.wait_for(|picture| picture.pixel(100, 75) == GREEN);

    // It can be clicked where it is now, and not where it was.
    app.click(25, 25);
    app.click(175, 25);
    let picture = app.wait_for(|picture| picture.pixel(175, 25) == BLUE);
    assert_eq!(picture.pixel(25, 25), WHITE);
}

#[test]
fn animates_all_kinds_of_styles() {
    let mut app = open("Animations", 200, 100);
    // The others make room for the third, which gets wider.
    let picture = app.wait_for(|picture| picture.pixel(130, 10) == BLACK);
    assert_eq!(picture.pixel(10, 10), WHITE);
    assert_eq!(picture.pixel(30, 10), BLUE);
    assert_eq!(picture.pixel(42, 10), RED);
    assert_eq!(picture.pixel(98, 10), RED);
    assert_eq!(picture.pixel(110, 10), WHITE);
    assert_eq!(picture.pixel(110, 60), GREEN);
    assert_eq!(picture.pixel(150, 49), BLUE);
    assert_eq!(picture.pixel(150, 51), WHITE);

    // Then there's nothing left to do.
    app.measure(Duration::from_millis(200), 60, |_| {});
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert_eq!(measured.frames, 0);
}

#[test]
fn follows_scrolling_in_the_same_frame() {
    let mut app = open("PinnedBar", 100, 200);
    app.wait_for(|picture| picture.pixel(50, 10) == BLUE);
    app.move_mouse(50, 100);
    let mut steps = 0;
    app.watch(
        Duration::from_secs(2),
        60,
        |app| {
            // It also stops now and then.
            steps += 1;
            if steps % 10 < 7 {
                app.swipe(0.0, 7.0);
            }
        },
        |picture| {
            let height = (0..200).filter(|y| picture.pixel(50, *y) == BLUE).count();
            assert_eq!((picture.pixel(50, 0), height), (BLUE, 20));
        },
    );
    app.wait_for(|picture| picture.pixel(50, 21)[0] > 20);
}
