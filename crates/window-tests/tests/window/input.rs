//! Checks how views respond to the mouse.

use crate::{open, open_scaled};

const WHITE: [u8; 3] = [255, 255, 255];
const RED: [u8; 3] = [255, 0, 0];
const YELLOW: [u8; 3] = [255, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const PRESSED: [u8; 3] = [0, 255, 0];
const HOVERED: [u8; 3] = PRESSED;

#[test]
fn clicks_miss_what_is_cut_off() {
    let mut app = open("ClippedButton", 300, 100);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);

    // The front button would be here if it weren't cut off.
    app.click(150, 50);
    let picture = app.wait_for(|picture| picture.pixel(150, 50) == PRESSED);
    assert_eq!(picture.pixel(50, 50), RED);

    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == PRESSED);
}

#[test]
fn clicks_follow_transforms() {
    let mut app = open("TurnedButton", 200, 200);
    // Upright, so it doesn't reach the sides.
    let picture = app.wait_for(|picture| picture.pixel(100, 100) == RED);
    assert_eq!(picture.pixel(50, 100), WHITE);
    app.click(100, 150);
    app.wait_for(|picture| picture.pixel(100, 100) == PRESSED);
}

#[test]
fn clicks_land_on_screens_with_more_pixels() {
    let mut app = open_scaled("TurnedButton", 200, 200, 1.5);
    app.wait_for(|picture| picture.pixel(150, 150) == RED);
    app.click(100, 150);
    app.wait_for(|picture| picture.pixel(150, 150) == PRESSED);
}

/// The backgrounds are looked at just below the top of a line, above the letters.
#[test]
fn clicks_links_inside_text() {
    // On either of its lines.
    for (x, y) in [(75, 15), (30, 45)] {
        let mut app = open("LinkInText", 200, 100);
        let picture = app.wait_for(|picture| picture.pixel(75, 2) == RED);
        assert_eq!(picture.pixel(10, 32), RED);
        assert_eq!(picture.pixel(10, 2), YELLOW);
        app.click(x, y);
        let picture = app.wait_for(|picture| picture.pixel(75, 2) == PRESSED);
        assert_eq!(picture.pixel(10, 2), YELLOW);
    }

    let mut app = open("LinkInText", 200, 100);
    app.wait_for(|picture| picture.pixel(10, 2) == YELLOW);
    app.click(20, 15);
    let picture = app.wait_for(|picture| picture.pixel(10, 2) == BLUE);
    assert_eq!(picture.pixel(75, 2), RED);
}

/// Its buttons are at 50, 150 and so on.
#[test]
fn shows_what_is_hovered() {
    let mut app = open("HoveredButtons", 200, 200);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.move_mouse(50, 50);
    let picture = app.wait_for(|picture| picture.pixel(50, 50) == HOVERED);
    assert_eq!(picture.pixel(50, 150), RED);
    app.move_mouse(50, 150);
    app.wait_for(|picture| picture.pixel(50, 50) == RED && picture.pixel(50, 150) == HOVERED);
    // Next to it, and out of the window.
    app.move_mouse(150, 150);
    app.wait_for(|picture| picture.pixel(50, 150) == RED);
    app.move_mouse(50, 150);
    app.wait_for(|picture| picture.pixel(50, 150) == HOVERED);
    app.remove_mouse();
    app.wait_for(|picture| picture.pixel(50, 150) == RED);
}

#[test]
fn hovers_views_that_move_under_the_mouse() {
    let mut app = open("HoveredButtons", 200, 200);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.move_mouse(50, 80);
    app.wait_for(|picture| picture.pixel(50, 50) == HOVERED);
    // The first button now ends at 50.
    app.turn_wheel(1);
    app.wait_for(|picture| picture.pixel(50, 25) == RED && picture.pixel(50, 80) == HOVERED);
    app.turn_wheel(-1);
    app.wait_for(|picture| picture.pixel(50, 80) == HOVERED && picture.pixel(50, 120) == RED);
    // The next one takes its place.
    app.press();
    app.release();
    app.wait_for(|picture| picture.pixel(50, 80) == HOVERED && picture.pixel(50, 120) == RED);
    app.wait_for(|picture| picture.pixel(50, 180) == RED);
}

#[test]
fn right_clicks_do_not_press() {
    let mut app = open("HoveredButtons", 200, 400);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.right_click(50, 50);
    // The last button would have moved up.
    let picture = app.wait_for(|picture| picture.pixel(150, 50) == BLUE);
    assert_eq!(picture.pixel(50, 350), RED);
}

#[test]
fn shows_cursors() {
    let mut app = open("Cursors", 300, 100);
    app.wait_for(|picture| picture.pixel(25, 25) == RED);
    for (x, cursor) in [
        (25, Some("pointer")),
        (75, Some("text")),
        (125, None),
        (175, Some("nesw-resize")),
        (250, Some("default")),
    ] {
        app.move_mouse(x, 25);
        app.wait_for_cursor(cursor);
    }
    // It also changes without the mouse moving.
    app.move_mouse(175, 25);
    app.press();
    app.wait_for_cursor(Some("grabbing"));
}
