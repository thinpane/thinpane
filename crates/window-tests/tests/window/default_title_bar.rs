//! Checks windows on desktops that draw no title bars, where the host draws one of its own.

use std::time::Duration;

use thinpane_testing::{App, Key, Picture};

use crate::{command, title_bar::assert_surroundings};

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// How high it is. The app starts below it.
const HEIGHT: u32 = 32;

/// Its buttons, in windows that are 300 wide.
const MINIMIZE: (u32, u32) = (228, 16);
const MAXIMIZE: (u32, u32) = (256, 16);
const CLOSE: (u32, u32) = (284, 16);

/// Where nothing in it is.
const EMPTY: (u32, u32) = (60, 16);

fn open(name: &str, scale: f64) -> App {
    let size = (300, 100 + HEIGHT as i32);
    App::launch_without_title_bars(command(name), Some(size), scale)
}

/// Whether the app's button was pressed this many times.
fn counts(count: u8) -> impl Fn(&Picture) -> bool {
    move |picture| picture.pixel(25, HEIGHT + 20) == [0, count * 50, 0]
}

fn is_ready(picture: &Picture) -> bool {
    picture.pixel(100, HEIGHT) == RED
}

fn is_maximized(picture: &Picture) -> bool {
    (picture.width(), picture.height()) == (400, 300) && picture.pixel(100, 299) == BLUE
}

fn drag(app: &mut App, (x, y): (u32, u32)) {
    app.move_mouse(x, y);
    app.press();
    for step in 1..=10 {
        app.move_mouse(x + step, y);
    }
    app.release();
}

#[test]
fn looks_right() {
    let show = |name, scale, file: &str| {
        let mut app = open(name, scale);
        let (x, y) = ((150.0 * scale) as u32, (100.0 * scale) as u32);
        app.wait_for(|picture| picture.pixel(x, y) == RED);
        // It looks different until it has the keyboard.
        app.run_for(Duration::from_millis(200));
        assert_surroundings(&app, file);
        app
    };
    show("Plain window", 1.5, "DefaultTitleBar@1.5x");
    show("Plain window", 2.0, "DefaultTitleBar@2x");
    show("Dark window", 2.0, "DefaultTitleBarDark@2x");
    let mut app = show("Plain window", 1.0, "DefaultTitleBar");
    app.move_mouse(CLOSE.0, CLOSE.1);
    app.run_for(Duration::from_millis(200));
    assert_surroundings(&app, "DefaultTitleBarHovered");
    app.press();
    app.run_for(Duration::from_millis(200));
    assert_surroundings(&app, "DefaultTitleBarPressed");
    app.move_mouse(EMPTY.0, EMPTY.1);
    app.release();
    app.focus(false);
    app.run_for(Duration::from_millis(200));
    assert_surroundings(&app, "DefaultTitleBarUnfocused");
    app.maximize(true);
    app.wait_for(is_maximized);
    app.run_for(Duration::from_millis(200));
    assert_surroundings(&app, "DefaultTitleBarMaximized");
}

#[test]
fn has_buttons() {
    let mut app = open("Plain window", 1.0);
    app.wait_for(is_ready);
    // One that's left while it's held does nothing, and neither does what's under the mouse.
    app.move_mouse(CLOSE.0, CLOSE.1);
    app.press();
    app.move_mouse(25, HEIGHT + 20);
    app.release();
    app.click(MINIMIZE.0, MINIMIZE.1);
    app.wait_until_minimized();
    app.click(MAXIMIZE.0, MAXIMIZE.1);
    app.wait_for(is_maximized);
    // They stay on the right.
    app.click(MAXIMIZE.0 + 100, MAXIMIZE.1);
    app.wait_for(|picture| picture.width() == 300 && is_ready(picture) && counts(0)(picture));
    app.click(299, 0);
    assert!(app.wait_until_ended().success());
}

#[test]
fn acts_like_title_bars_do() {
    let mut app = open("Plain window", 1.0);
    app.wait_for(is_ready);
    drag(&mut app, EMPTY);
    app.wait_for_moves(1);
    app.right_click(EMPTY.0, EMPTY.1);
    app.wait_for_window_menu(EMPTY.0 as i32, EMPTY.1 as i32);
    app.run_for(Duration::from_millis(500));
    app.click(EMPTY.0, EMPTY.1);
    app.click(EMPTY.0, EMPTY.1);
    app.wait_for(is_maximized);
    app.run_for(Duration::from_millis(500));
    app.click(EMPTY.0, EMPTY.1);
    app.click(EMPTY.0, EMPTY.1);
    app.wait_for(|picture| picture.width() == 300 && is_ready(picture));
    for (x, y, edge) in [
        (100, -3, "Top"),
        (305, 10, "TopRight"),
        (100, 135, "Bottom"),
    ] {
        app.move_mouse_around(x, y);
        app.press();
        app.release();
        app.wait_for_resize(edge);
    }
    assert_eq!(app.moves(), 1);
}

#[test]
fn is_only_for_itself() {
    let mut app = open("Plain window", 1.0);
    app.wait_for(is_ready);
    // The app's button would be here, but the title bar is on top.
    app.click(25, HEIGHT - 5);
    app.click(25, HEIGHT + 5);
    app.wait_for(counts(1));
    app.tap(25, HEIGHT + 5);
    app.wait_for(counts(2));
}

#[test]
fn has_buttons_for_fingers() {
    let mut app = open("Plain window", 1.0);
    app.wait_for(is_ready);
    // One that's left does nothing.
    app.put_finger(0, CLOSE.0, CLOSE.1);
    app.move_finger(0, EMPTY.0, EMPTY.1);
    app.lift_finger(0);
    app.tap(MAXIMIZE.0, MAXIMIZE.1);
    app.wait_for(is_maximized);
    app.tap(EMPTY.0, EMPTY.1);
    app.tap(EMPTY.0 + 5, EMPTY.1);
    app.wait_for(|picture| picture.width() == 300 && is_ready(picture));
    app.tap(25, HEIGHT + 5);
    app.wait_for(counts(1));
    app.tap(CLOSE.0, CLOSE.1);
    assert!(app.wait_until_ended().success());
}

#[test]
fn leaves_the_app_its_size() {
    let mut app = App::launch_without_title_bars(command("Plain window"), None, 1.0);
    let has_size = |picture: &Picture| {
        (picture.width(), picture.height()) == (800, 600 + HEIGHT) && picture.pixel(400, 300) == RED
    };
    for _ in 0..2 {
        app.wait_for(has_size);
        app.maximize(true);
        app.wait_for(is_maximized);
        app.maximize(false);
    }
    app.wait_for(has_size);
    assert_eq!(app.min_size().1, HEIGHT as i32);
}

#[test]
fn is_gone_in_full_screen() {
    let mut app = open("Plain window", 1.0);
    app.wait_for(is_ready);
    app.press_key(&[], Key::F11);
    app.wait_for(|picture| picture.width() == 400 && picture.pixel(200, 0) == RED);
    app.press_key(&[], Key::F11);
    app.wait_for(|picture| {
        picture.width() == 300 && is_ready(picture) && picture.pixel(200, 0) != RED
    });
}
