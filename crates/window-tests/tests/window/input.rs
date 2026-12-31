//! Checks how views respond to the mouse and the keyboard.

use thinpane_testing::{Board, Key, Picture};

use crate::{assert_picture, open, open_scaled};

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

/// The bars are 20 longer for each event.
#[test]
fn enters_views_without_moving() {
    let mut app = open("StillMouse", 200, 200);
    app.wait_for(|picture| picture.pixel(100, 25) == BLUE);
    let count = |picture: &Picture, y, color| {
        let is_colored = |index: &u32| picture.pixel(index * 20 + 10, y) == color;
        (0..10).filter(is_colored).count()
    };
    let entered = |picture: &Picture| count(picture, 125, RED);
    let moved = |picture: &Picture| count(picture, 175, [0, 255, 0]);
    app.move_mouse(100, 25);
    app.wait_for(|picture| entered(picture) == 1 && moved(picture) == 1);
    app.press_key(&[], Key::Tab);
    app.wait_for(|picture| picture.pixel(100, 25) == YELLOW && entered(picture) == 2);
    app.press_key(&[], Key::Tab);
    app.wait_for(|picture| picture.pixel(100, 25) == BLUE && entered(picture) == 3);
    // Only the real one counts.
    app.move_mouse(100, 30);
    let picture = app.wait_for(|picture| moved(picture) > 1);
    assert_eq!((entered(&picture), moved(&picture)), (3, 2));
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

#[test]
fn shows_cursors_of_links_inside_text() {
    for (name, around) in [
        ("LinkCursors", "default"),
        ("SelectableLinkCursors", "text"),
    ] {
        let mut app = open(name, 200, 100);
        app.wait_for(|picture| picture.pixel(80, 45) == BLUE);
        for (x, y, cursor) in [
            (20, 15, around),
            (75, 15, "pointer"),
            // After the end of the line.
            (97, 15, around),
            (15, 45, "pointer"),
            (55, 45, "help"),
            (80, 45, "pointer"),
            (20, 15, around),
        ] {
            app.move_mouse(x, y);
            app.wait_for_cursor(Some(cursor));
        }
        if around == "text" {
            app.press();
            app.move_mouse(75, 15);
            app.move_mouse(99, 45);
            app.release();
            app.press_key(&[Key::Ctrl], Key::C);
            assert!(
                app.wait_for_offer(Board::Clipboard)
                    .ends_with("the website")
            );
        }
        // It also changes without the mouse moving.
        app.click(75, 15);
        app.wait_for_cursor(Some("progress"));
    }
}

/// Those that can be focused are at 25, 125 and 475.
#[test]
fn moves_focus_with_the_keyboard() {
    const FOCUSED: [u8; 3] = [0, 255, 0];
    let mut app = open("FocusedButtons", 150, 200);
    app.wait_for(|picture| picture.pixel(50, 25) == RED);
    app.press_key(&[], Key::Tab);
    app.wait_for(|picture| picture.pixel(50, 25) == FOCUSED);
    // It skips the disabled and the hidden one.
    app.press_key(&[], Key::Tab);
    let picture =
        app.wait_for(|picture| picture.pixel(50, 25) == RED && picture.pixel(50, 125) == FOCUSED);
    assert_eq!(picture.pixel(50, 75), RED);
    assert_picture("Focus", &picture);

    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| picture.pixel(50, 125) == BLUE);
    app.press_key(&[Key::Shift], Key::Tab);
    app.wait_for(|picture| picture.pixel(50, 25) == FOCUSED);
    app.press_key(&[], Key::Space);
    app.wait_for(|picture| picture.pixel(50, 25) == BLUE);

    // The last comes before the first. It has to scroll to the end for it.
    app.press_key(&[Key::Shift], Key::Tab);
    app.wait_for(|picture| picture.pixel(50, 175) == FOCUSED);
    // It focuses the first, which scrolls back.
    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| picture.pixel(50, 25) == FOCUSED && picture.pixel(50, 125) == RED);
}

#[test]
fn clicks_focus_without_a_mark() {
    let mut app = open("FocusedButtons", 150, 200);
    app.wait_for(|picture| picture.pixel(50, 25) == RED);
    app.move_mouse(50, 25);
    app.press();
    let is_even =
        |picture: &Picture, color| picture.pixel(50, 25) == color && picture.pixel(50, 1) == color;
    app.wait_for(|picture| is_even(picture, PRESSED));
    app.release();
    app.wait_for(|picture| is_even(picture, BLUE));
    // Next to it, which takes the focus away.
    app.click(125, 25);
    app.wait_for(|picture| is_even(picture, RED));
    app.press_key(&[], Key::Tab);
    app.wait_for(|picture| picture.pixel(50, 25) == PRESSED && picture.pixel(50, 1) != PRESSED);
}

/// Each press has to see what the one before it did, also when they come faster than the app
/// draws.
#[test]
fn draws_between_shortcuts() {
    let mut app = open("QuickPresses", 200, 50);
    app.wait_for(|picture| picture.pixel(5, 25) == BLUE);
    for _ in 0..6 {
        app.press_key(&[], Key::Down);
    }
    app.wait_for(|picture| picture.pixel(125, 25) == BLUE && picture.pixel(135, 25) == WHITE);
}

#[test]
fn runs_shortcuts() {
    let mut app = open("Shortcuts", 200, 200);
    app.wait_for(|picture| picture.pixel(25, 175) == [0, 255, 0]);
    let count = |picture: &Picture| {
        let is_red = |index: &u32| picture.pixel(index * 50 + 25, 25) == RED;
        (0..4).filter(is_red).count()
    };
    let is_open = |picture: &Picture| picture.pixel(25, 125) == YELLOW;
    // The button gets the focus, but not what shortcuts take.
    app.press_key(&[], Key::Tab);
    app.press_key(&[Key::Ctrl], Key::K);
    app.wait_for(|picture| count(picture) == 1);
    app.hold_key(&[Key::Ctrl], Key::K);
    app.wait_for(|picture| count(picture) == 2);
    app.press_key(&[Key::Ctrl], Key::K);
    let picture = app.wait_for(|picture| count(picture) == 3);
    assert_eq!(picture.pixel(100, 75), BLUE);
    // It's switched off now.
    app.press_key(&[Key::Ctrl], Key::K);
    let picture = app.wait_for(|picture| picture.pixel(100, 75) == [0, 255, 0]);
    assert_eq!(count(&picture), 3);

    // The dialog gets Escape first.
    app.press_key(&[Key::Shift], Key::Slash);
    app.wait_for(is_open);
    app.press_key(&[], Key::Escape);
    let picture = app.wait_for(|picture| !is_open(picture));
    assert_eq!(count(&picture), 3);
    app.press_key(&[], Key::Escape);
    app.wait_for(|picture| count(picture) == 0);
}
