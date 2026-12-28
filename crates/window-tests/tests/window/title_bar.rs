//! Checks windows whose title bar the app draws itself.

use std::time::Duration;

use test_compositor::{App, Picture};

use crate::open;

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];

/// Where nothing in the title bar is.
const EMPTY: (u32, u32) = (100, 20);

/// Whether its button was pressed this many times.
fn counts(count: u8) -> impl Fn(&Picture) -> bool {
    move |picture| picture.pixel(25, 20) == [0, count * 50, 0]
}

fn is_ready(picture: &Picture) -> bool {
    picture.pixel(EMPTY.0, EMPTY.1) == YELLOW
}

fn drag(app: &mut App, (x, y): (u32, u32)) {
    app.move_mouse(x, y);
    app.press();
    // The app takes a moment to say what was pressed.
    for step in 1..=20 {
        app.move_mouse(x + step, y);
        app.run_for(Duration::from_millis(10));
    }
    app.release();
}

#[test]
fn moves_the_window() {
    let mut app = open("TitleBar", 200, 100);
    app.wait_for(is_ready);
    app.wait_for_title_bar(false);
    // Neither what's in it nor what's below it does.
    drag(&mut app, (25, 20));
    drag(&mut app, (160, 10));
    drag(&mut app, (100, 80));
    assert_eq!(app.moves(), 0);
    drag(&mut app, EMPTY);
    app.wait_for_moves(1);
    // The button is let go, so this is another press.
    app.click(25, 20);
    app.wait_for(counts(2));
    drag(&mut app, EMPTY);
    app.wait_for_moves(2);
}

#[test]
fn maximizes_with_double_clicks() {
    let mut app = open("TitleBar", 200, 100);
    app.wait_for(is_ready);
    let double_click = |app: &mut App, (x, y)| {
        app.click(x, y);
        app.click(x, y);
    };
    double_click(&mut app, EMPTY);
    app.wait_for(|picture| picture.width() == 400 && picture.pixel(100, 80) == BLUE);
    // The button only counts.
    double_click(&mut app, (25, 20));
    app.wait_for(|picture| picture.width() == 400 && counts(2)(picture));
    double_click(&mut app, (100, 21));
    app.wait_for(|picture| picture.width() == 200 && picture.pixel(100, 80) == RED);
    assert_eq!(app.moves(), 0);
}

#[test]
fn resizes_from_the_edges() {
    let mut app = open("TitleBar", 200, 100);
    app.wait_for(is_ready);
    for (x, y, edge, cursor) in [
        (100, 0, "Top", "n-resize"),
        (100, 99, "Bottom", "s-resize"),
        (0, 50, "Left", "w-resize"),
        (199, 50, "Right", "e-resize"),
        (0, 0, "TopLeft", "nw-resize"),
        (190, 2, "TopRight", "ne-resize"),
        (2, 90, "BottomLeft", "sw-resize"),
        (199, 99, "BottomRight", "se-resize"),
    ] {
        app.click(x, y);
        app.wait_for_resize(edge);
        app.wait_for_cursor(Some(cursor));
    }
    // The button in the corner is only pressed away from it.
    app.click(25, 20);
    app.wait_for(counts(1));
    app.wait_for_cursor(Some("default"));
    // What's held can be dragged to an edge.
    app.press();
    app.move_mouse(1, 20);
    app.release();
    app.wait_for(counts(2));

    app.maximize(true);
    app.wait_for(|picture| picture.width() == 400);
    app.click(0, 20);
    app.wait_for(counts(3));
    assert!(app.take_resized().is_empty());
}

#[test]
fn opens_the_menu_of_the_window() {
    let mut app = open("TitleBar", 200, 100);
    app.wait_for(is_ready);
    app.right_click(EMPTY.0, EMPTY.1);
    app.wait_for_window_menu(100, 20);
}

#[test]
fn other_windows_can_have_one() {
    let mut app = open("Other window with TitleBar", 200, 100);
    app.wait_for_title_bar(true);
    app.use_window(1);
    app.wait_for(is_ready);
    app.wait_for_title_bar(false);
    drag(&mut app, EMPTY);
    app.wait_for_moves(1);
}
