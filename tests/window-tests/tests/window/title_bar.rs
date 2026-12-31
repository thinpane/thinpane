//! Checks windows whose title bar the app draws itself.

use std::time::Duration;

use thinpane_testing::{App, Picture};

use crate::{assert_picture, open, open_scaled};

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
        (100, -1, "Top", "n-resize"),
        (100, 109, "Bottom", "s-resize"),
        (-10, 50, "Left", "w-resize"),
        (200, 50, "Right", "e-resize"),
        (-3, -3, "TopLeft", "nw-resize"),
        (190, -2, "TopRight", "ne-resize"),
        (-2, 90, "BottomLeft", "sw-resize"),
        (205, 105, "BottomRight", "se-resize"),
    ] {
        app.move_mouse_around(x, y);
        app.press();
        app.release();
        app.wait_for_resize(edge);
        app.wait_for_cursor(Some(cursor));
    }
    // Further away, presses are for what's behind the window.
    app.move_mouse_around(-11, 50);
    app.press();
    app.release();
    // The button reaches to the edge.
    app.click(0, 20);
    app.wait_for(counts(1));
    app.wait_for_cursor(Some("default"));
    // What's held can be dragged over it.
    app.press();
    app.move_mouse_around(-5, 20);
    app.move_mouse(1, 20);
    app.release();
    app.wait_for(counts(2));

    app.maximize(true);
    app.wait_for(|picture| picture.width() == 400);
    app.click(0, 20);
    app.wait_for(counts(3));
    assert!(app.take_resized().is_empty());
}

/// Checks the window with its shadow, on a color that isn't in either.
pub fn assert_surroundings(app: &App, name: &str) {
    let picture = app.surroundings().unwrap().on([128, 192, 255]);
    assert_picture(name, &picture);
}

#[test]
fn has_a_shadow_and_round_corners() {
    for (scale, suffix) in [(1.0, ""), (1.5, "@1.5x"), (2.0, "@2x")] {
        let mut app = open_scaled("TitleBar", 200, 100, scale);
        app.wait_for(|picture| picture.pixel(100, 20) == YELLOW);
        // It looks different until it has the keyboard.
        app.run_for(Duration::from_millis(200));
        assert_surroundings(&app, &format!("TitleBar{suffix}"));
        if scale == 1.0 {
            app.focus(false);
            app.run_for(Duration::from_millis(200));
            assert_surroundings(&app, "TitleBarUnfocused");
        }
    }
}

#[test]
fn has_no_shadow_where_it_is_tiled() {
    let mut app = open("TitleBar", 200, 100);
    app.wait_for(is_ready);
    app.tile();
    app.wait_for(|picture| picture.height() == 300 && is_ready(picture));
    app.run_for(Duration::from_millis(100));
    assert_surroundings(&app, "TitleBarTiled");
    app.move_mouse_around(203, 150);
    app.press();
    app.release();
    app.wait_for_resize("Right");
}

#[test]
fn keeps_its_size_when_it_was_maximized() {
    // This one chooses its size itself.
    let mut app = open("Other window with TitleBar", 200, 100);
    app.use_window(1);
    for _ in 0..3 {
        app.wait_for(|picture| {
            (picture.width(), picture.height()) == (200, 100) && picture.pixel(100, 80) == RED
        });
        app.maximize(true);
        app.wait_for(|picture| picture.width() == 400 && picture.pixel(100, 80) == BLUE);
        let surroundings = app.surroundings().unwrap();
        assert_eq!((surroundings.width(), surroundings.height()), (400, 300));
        app.maximize(false);
    }
}

#[test]
fn fingers_press_what_is_in_it() {
    let mut app = open("TitleBar", 200, 100);
    app.wait_for(is_ready);
    app.tap(45, 5);
    app.wait_for(counts(1));
}

#[test]
fn input_methods_know_where_the_cursor_is() {
    let mut app = open("TitleBarSearch", 200, 100);
    app.wait_for(is_ready);
    app.click(20, 20);
    // It's in the shadow's surface, which is 24 larger on each side.
    let typing = app.wait_for_typing(|typing| typing.is_enabled && typing.cursor != [0; 4]);
    let [x, y, ..] = typing.cursor;
    assert_eq!(x, 24);
    assert!((24..64).contains(&y), "{y}");
    assert_eq!(app.moves(), 0);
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
