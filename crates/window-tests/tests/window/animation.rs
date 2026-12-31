//! Checks animations that run without JavaScript.

use std::time::Duration;

use thinpane_testing::Picture;

use crate::{assert_picture, open};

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
    assert_eq!(picture.pixel(170, 40), RED);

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

#[test]
fn animates_changes_of_the_layout() {
    const YELLOW: [u8; 3] = [255, 255, 0];
    let is_gray = |[red, green, blue]: [u8; 3]| red == green && green == blue && red % 255 != 0;
    let has_second_line =
        |picture: &Picture| (0..200).any(|x| (62..78).any(|y| picture.pixel(x, y)[0] < 128));

    let mut app = open("LayoutAnimations", 200, 100);
    let picture = app.wait_for(|picture| picture.pixel(100, 90) == BLUE);
    assert_eq!(picture.pixel(25, 10), RED);
    assert_eq!(picture.pixel(25, 30), BLACK);
    assert!(has_second_line(&picture));

    app.click(100, 90);
    let picture = app.wait_for(|picture| picture.pixel(100, 10) == RED);
    assert_eq!(picture.pixel(2, 10), WHITE);
    assert_eq!(picture.pixel(198, 10), WHITE);
    assert!(is_gray(picture.pixel(25, 30)));
    assert!(is_gray(picture.pixel(175, 30)));
    // The text has its new lines from the start, while the space for it grows.
    assert!(!has_second_line(&picture));
    assert_eq!(picture.pixel(2, 70), YELLOW);
    assert_eq!(picture.pixel(198, 70), WHITE);

    // The app doesn't know what's fading out anymore.
    app.click(25, 30);
    // React Native can say that it's over just before the last frame.
    let picture = app.wait_for(|picture| {
        assert_ne!(picture.pixel(100, 90), RED);
        picture.pixel(100, 90) == GREEN && picture.pixel(25, 30) == WHITE
    });
    assert_eq!(picture.pixel(2, 10), WHITE);
    assert_eq!(picture.pixel(198, 10), RED);
    assert_eq!(picture.pixel(175, 30), BLACK);
    assert_eq!(picture.pixel(198, 70), YELLOW);

    // Then there's nothing left to do.
    app.measure(Duration::from_millis(200), 60, |_| {});
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert_eq!(measured.frames, 0);
}

#[test]
fn turns_around_in_the_middle_of_a_layout_animation() {
    let left = |picture: &Picture| (0..200).find(|x| picture.pixel(*x, 10) == RED);
    let mut app = open("LayoutAnimations", 200, 100);
    app.wait_for(|picture| picture.pixel(100, 90) == BLUE);
    app.click(100, 90);
    app.wait_for(|picture| left(picture) > Some(70));
    app.click(100, 90);
    let mut positions = Vec::new();
    app.watch(
        Duration::from_millis(1500),
        60,
        |_| {},
        |picture| positions.push(left(picture).unwrap()),
    );
    assert_eq!(positions.last(), Some(&0));
    assert!(*positions.iter().max().unwrap() < 140, "{positions:?}");
    for pair in positions.windows(2) {
        assert!(pair[0].abs_diff(pair[1]) < 40, "{positions:?}");
    }
}

#[test]
fn indicators_turn_until_stopped() {
    let mut app = open("Indicator", 60, 60);
    for _ in 0..2 {
        app.wait_for(|picture| picture.pixel(3, 30) == RED);
        app.wait_for(|picture| picture.pixel(3, 30) == WHITE);
    }
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert!(measured.frames > 20);

    // Stopped but shown, not shown, and then gone. None of it takes any work.
    for is_shown in [true, false, false] {
        app.click(30, 30);
        app.wait_for(|picture| {
            let is_red = |x| (0..60).any(|y| picture.pixel(x, y) == RED);
            (0..60).any(is_red) == is_shown
        });
        app.measure(Duration::from_millis(200), 60, |_| {});
        let measured = app.measure(Duration::from_millis(500), 60, |_| {});
        assert_eq!(measured.frames, 0);
    }
}

#[test]
fn draws_controls() {
    for (name, height) in [
        ("Buttons", 286),
        ("Switches", 112),
        ("StoppedIndicators", 156),
    ] {
        let mut app = open(name, 240, height);
        let picture = app.wait_for(|picture| picture.pixel(239, 0) == [32, 32, 32]);
        assert_picture(name, &picture);
    }
}

#[test]
fn buttons_react_to_the_mouse() {
    let mut app = open("UsedButtons", 200, 200);
    let color = app
        .wait_for(|picture| picture.pixel(20, 10) != WHITE)
        .pixel(20, 10);
    let is_darker = |one: [u8; 3], other: [u8; 3]| one[2] < other[2];
    app.move_mouse(20, 10);
    let hovered = app
        .wait_for(|picture| is_darker(picture.pixel(20, 10), color))
        .pixel(20, 10);
    app.press();
    app.wait_for(|picture| is_darker(picture.pixel(20, 10), hovered));
    app.release();
    app.wait_for(|picture| picture.pixel(20, 10) == hovered);
    app.move_mouse(20, 190);
    app.wait_for(|picture| picture.pixel(20, 10) == color);
}

#[test]
fn draws_nothing_for_what_is_out_of_view() {
    let mut app = open("IndicatorBelow", 60, 100);
    app.wait_for(|picture| picture.pixel(30, 50) == BLUE);
    app.wait_for(|picture| picture.pixel(30, 50) == GREEN);
    // It takes a moment to notice.
    app.measure(Duration::from_millis(800), 60, |_| {});
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert_eq!(measured.frames, 0);

    // It turns as soon as it can be seen, and is left alone again after.
    app.move_mouse(30, 50);
    app.turn_wheel(20);
    for _ in 0..2 {
        app.wait_for(|picture| picture.pixel(3, 70) == RED);
        app.wait_for(|picture| picture.pixel(3, 70) == WHITE);
    }
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert!(measured.frames > 20);
    app.turn_wheel(-20);
    app.wait_for(|picture| picture.pixel(30, 50) == GREEN);
    // The scrollbar has to go too.
    app.measure(Duration::from_millis(2000), 60, |_| {});
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert_eq!(measured.frames, 0);
}
