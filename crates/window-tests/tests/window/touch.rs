//! Checks how views respond to fingers on a touchscreen.

use std::time::Duration;

use test_compositor::{App, Picture};

use crate::{assert_picture, open};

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

/// Runs the app for a time, in milliseconds.
fn wait(app: &mut App, duration: u64) {
    app.watch(Duration::from_millis(duration), 60, |_| {}, |_| {});
}

/// Each row is 4 high, and as dark as its number. A press would scroll to number 100.
#[test]
fn scrolls_with_a_finger() {
    let mut app = open("Glides", 100, 200);
    let shows = |row: u8| move |picture: &Picture| picture.pixel(50, 10) == [255 - row; 3];
    app.wait_for(shows(2));
    app.put_finger(0, 50, 150);
    // It only starts after 8 pixels, and never sideways.
    app.move_finger(0, 50, 145);
    app.move_finger(0, 90, 145);
    app.move_finger(0, 50, 102);
    app.wait_for(shows(12));
    app.move_finger(0, 50, 122);
    app.wait_for(shows(7));

    // Another finger changes nothing until the first is gone, and presses nothing.
    app.put_finger(1, 30, 150);
    app.move_finger(1, 30, 110);
    app.move_finger(0, 50, 102);
    app.wait_for(shows(12));
    app.lift_finger(0);
    app.move_finger(1, 30, 70);
    app.wait_for(shows(22));
    // Fingers that stop first throw nothing.
    wait(&mut app, 200);
    app.lift_finger(1);
    wait(&mut app, 200);
    app.tap(99, 199);
    app.wait_for(shows(22));

    app.tap(50, 150);
    app.wait_for(shows(102));
}

#[test]
fn throws_and_catches_with_a_finger() {
    let mut app = open("Glides", 100, 200);
    app.wait_for(|picture| picture.pixel(50, 10) == [253; 3]);
    let mut flick = |tap_at: u32| {
        let mut places = Vec::new();
        let mut frame = 0;
        app.watch(
            Duration::from_millis(1500),
            60,
            |app| {
                frame += 1;
                match frame {
                    1 => app.put_finger(0, 50, 150),
                    2..=8 => app.move_finger(0, 50, 150 - (frame - 1) * 8),
                    9 => app.lift_finger(0),
                    _ if frame == tap_at => app.tap(50, 150),
                    _ => {}
                }
            },
            |picture| places.push(255 - picture.pixel(50, 10)[0]),
        );
        assert!(places.is_sorted(), "{places:?}");
        places[places.len() - 1]
    };
    // The finger moves it by 12 rows.
    let end = flick(0);
    assert!((20..90).contains(&end), "{end}");
    // A tap stops it, and isn't for the rows.
    let caught = flick(20);
    assert!(caught > end + 6 && caught < end + 50, "{end} {caught}");
}

#[test]
fn turns_pages_with_a_finger() {
    let mut app = open("Pages", 460, 240);
    app.wait_for(|picture| picture.pixel(60, 120) == RED);
    app.put_finger(0, 60, 200);
    for step in 1..=5 {
        app.move_finger(0, 60, 200 - step * 10);
        wait(&mut app, 16);
    }
    app.lift_finger(0);
    let is_second = |picture: &Picture| {
        picture.pixel(60, 21) == [255, 170, 0] && picture.pixel(60, 218) == [255, 170, 0]
    };
    app.wait_for(is_second);
}

#[test]
fn leaves_fingers_to_the_app() {
    let mut app = open("DraggedInList", 100, 200);
    app.wait_for(|picture| picture.pixel(25, 5) == RED);
    app.put_finger(0, 25, 40);
    // The app needs some time to say that it wants the finger.
    app.move_finger(0, 25, 36);
    app.wait_for(|picture| picture.pixel(25, 5) == BLUE);
    app.move_finger(0, 25, 60);
    app.wait_for(|picture| {
        picture.pixel(25, 15) == WHITE
            && picture.pixel(25, 30) == BLUE
            && picture.pixel(25, 69) == BLUE
    });
    app.move_finger(0, 25, 20);
    app.wait_for(|picture| picture.pixel(25, 25) == BLUE && picture.pixel(25, 35) == WHITE);
    app.lift_finger(0);
    app.wait_for(|picture| picture.pixel(25, 5) == RED && picture.pixel(25, 45) == RED);

    // Next to it, the list scrolls.
    app.put_finger(0, 75, 150);
    app.move_finger(0, 75, 122);
    app.wait_for(|picture| picture.pixel(25, 25) == RED && picture.pixel(25, 35) == WHITE);
}

/// The circle is around the middle of the first row, whose edges stay red.
#[test]
fn pulls_to_refresh() {
    let mut app = open("Pulled", 100, 220);
    let has_circle = |picture: &Picture| picture.pixel(50, 14) == WHITE;
    let has_none = |picture: &Picture| (0..60).all(|y| picture.pixel(50, y) == RED);
    let refreshes = |count: u32| {
        move |picture: &Picture| {
            let is_blue = |index: u32| picture.pixel(index * 20 + 10, 210) == BLUE;
            (0..count).all(is_blue) && !is_blue(count)
        }
    };
    app.wait_for(has_none);

    // Not far enough. The rows aren't pressed either.
    app.put_finger(0, 50, 30);
    app.move_finger(0, 50, 45);
    app.move_finger(0, 50, 110);
    app.wait_for(|picture| !has_none(picture));
    app.lift_finger(0);
    app.wait_for(has_none);

    // Back and forth, which scrolls nothing, and then far enough.
    app.put_finger(0, 50, 30);
    app.move_finger(0, 50, 45);
    app.move_finger(0, 50, 180);
    let picture = app.wait_for(has_circle);
    assert!(refreshes(0)(&picture));
    assert_picture("PulledToRefresh", &picture);
    app.move_finger(0, 50, 20);
    app.wait_for(has_none);
    for count in 1..=2 {
        app.move_finger(0, 50, 180);
        app.wait_for(has_circle);
        app.lift_finger(0);
        // It stays until the app is done.
        app.wait_for(refreshes(count));
        wait(&mut app, 300);
        let picture = app.wait_for(refreshes(count));
        assert!(has_circle(&picture));
        app.tap(90, 210);
        app.wait_for(has_none);
        app.put_finger(0, 50, 30);
        app.move_finger(0, 50, 45);
    }
    app.lift_finger(0);

    // Lower in the list this only scrolls, and a mouse doesn't pull.
    app.put_finger(0, 10, 150);
    app.move_finger(0, 10, 82);
    app.wait_for(|picture| picture.pixel(50, 5) != RED);
    wait(&mut app, 200);
    app.lift_finger(0);
    app.put_finger(0, 10, 30);
    app.move_finger(0, 10, 45);
    app.move_finger(0, 10, 190);
    app.lift_finger(0);
    app.wait_for(has_none);
    app.move_mouse(10, 30);
    app.press();
    app.move_mouse(10, 45);
    app.move_mouse(10, 190);
    app.release();
    wait(&mut app, 200);
    app.tap(10, 30);
    let picture = app.wait_for(|picture| picture.pixel(10, 30) == GREEN);
    assert!(refreshes(2)(&picture));
}
