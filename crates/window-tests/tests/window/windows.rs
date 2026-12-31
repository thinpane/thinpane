//! Checks apps with several windows.

use std::time::Duration;

use thinpane_testing::{App, Key, Picture};

use crate::{open, open_scaled};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const CYAN: [u8; 3] = [0, 255, 255];
const MAGENTA: [u8; 3] = [255, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

/// Whether the bar at the top is this long.
fn counts(count: u32) -> impl Fn(&Picture) -> bool {
    move |picture| {
        let is_long_enough = count == 0 || picture.pixel(count * 20 - 1, 10) == BLUE;
        is_long_enough && picture.pixel(count * 20, 10) == WHITE
    }
}

/// Opens the other window, and goes on with that.
fn open_other(app: &mut App) {
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.use_window(1);
    app.wait_for(|picture| (picture.width(), picture.height()) == (300, 200) && counts(0)(picture));
}

#[test]
fn shares_state_between_windows() {
    let mut app = open("Windows", 200, 100);
    open_other(&mut app);
    app.wait_for_title("Count 0");
    assert_eq!(app.min_size(), (150, 120));
    app.click(50, 45);
    app.wait_for(counts(1));
    app.wait_for_title("Count 1");
    app.use_window(0);
    app.wait_for(counts(1));
    app.wait_for_title("Windows");

    // It's gone with the component, and can open again.
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.use_window(1);
    app.wait_until_closed();
    app.use_window(0);
    app.click(50, 50);
    app.use_window(2);
    app.wait_for(counts(1));
    app.click(50, 45);
    app.wait_for(counts(2));
}

#[test]
fn windows_have_their_own_keyboard_and_mouse() {
    let mut app = open("Windows", 200, 100);
    open_other(&mut app);
    // A new window has the keyboard.
    app.press_key(&[Key::Ctrl], Key::K);
    app.wait_for(counts(5));
    app.use_window(0);
    app.focus(true);
    app.press_key(&[Key::Ctrl], Key::K);
    app.wait_for(counts(6));

    app.use_window(1);
    app.focus(true);
    app.press_key(&[], Key::Tab);
    app.press_key(&[], Key::Tab);
    app.wait_for(|picture| picture.pixel(150, 45) == GREEN);
    app.click(150, 85);
    app.press_key(&[], Key::A);
    app.press_key(&[], Key::B);
    app.wait_for(counts(2));

    app.move_mouse(150, 150);
    app.turn_wheel(3);
    app.wait_for(|picture| picture.pixel(150, 105) == GREEN);
    app.turn_wheel(-3);
    app.wait_for(|picture| picture.pixel(150, 150) == RED);
    app.put_finger(0, 150, 190);
    app.move_finger(0, 150, 150);
    app.move_finger(0, 150, 110);
    app.lift_finger(0);
    app.wait_for(|picture| picture.pixel(150, 190) == GREEN);
}

#[test]
fn modals_cover_their_own_window() {
    let mut app = open("Windows", 200, 100);
    open_other(&mut app);
    app.click(250, 45);
    let is_covered = |picture: &Picture| {
        [(0, 0), (299, 0), (0, 199), (299, 199)]
            .iter()
            .all(|(x, y)| picture.pixel(*x, *y) == MAGENTA)
    };
    app.wait_for(is_covered);
    app.use_window(0);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);

    app.click(50, 50);
    app.use_window(2);
    app.wait_for(|picture| picture.pixel(250, 45) == CYAN);
    app.click(250, 45);
    app.wait_for(is_covered);
    // It closes the modal, and then the window.
    app.press_key(&[], Key::Escape);
    app.wait_for(|picture| picture.pixel(250, 45) == CYAN);
    app.press_key(&[], Key::Escape);
    app.wait_until_closed();
}

#[test]
fn changes_how_one_window_is_shown() {
    let mut app = open("Windows", 200, 100);
    open_other(&mut app);
    app.press_key(&[], Key::F11);
    app.wait_for(|picture| (picture.width(), picture.height()) == (400, 300));
    app.press_key(&[], Key::F11);
    app.wait_for(|picture| picture.width() < 400);
    app.use_window(0);
    let picture = app.wait_for(|_| true);
    assert_eq!((picture.width(), picture.height()), (200, 100));
}

/// OpenGL drivers may choose what a window draws in next as soon as it follows another.
#[test]
fn resizes_while_another_window_draws() {
    let mut app = open("Busy window with another", 200, 100);
    app.use_window(1);
    app.wait_for(|picture| (picture.width(), picture.height()) == (200, 100));
    // Its frames are left out meanwhile, as they show the same.
    app.run_for(Duration::from_secs(1));
    for _ in 0..5 {
        app.maximize(true);
        app.wait_for(|picture| (picture.width(), picture.height()) == (400, 300));
        app.maximize(false);
        app.wait_for(|picture| (picture.width(), picture.height()) == (200, 100));
    }
}

#[test]
fn follows_the_scale_of_the_screen() {
    let mut app = open_scaled("Windows", 200, 100, 2.0);
    app.wait_for(|picture| picture.pixel(100, 100) == RED);
    app.click(50, 50);
    app.use_window(1);
    app.wait_for(|picture| {
        (picture.width(), picture.height()) == (600, 400) && picture.pixel(500, 90) == CYAN
    });
}

#[test]
fn asks_before_closing_another_window() {
    let mut app = open("Animated window", 200, 100);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.use_window(1);
    // Its own is the app's if it has none.
    app.wait_for_title("Animated window");
    app.wait_for(|picture| !picture.is_blank());
    app.request_close();
    app.wait_for_title("Really?");
    app.request_close();
    app.wait_until_closed();
    app.use_window(0);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    assert!(app.close().success());
}

#[test]
fn ends_with_the_main_window() {
    let mut app = open("Animated window", 200, 100);
    app.use_window(1);
    app.wait_for(|picture| !picture.is_blank());
    app.use_window(0);
    assert!(app.close().success());
}

/// The app is paced by the main window until that draws nothing any more.
#[test]
fn animates_while_the_main_window_is_hidden() {
    for name in ["Animated window", "Stepping window"] {
        let mut app = open(name, 200, 100);
        app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
        app.hide(true);
        app.use_window(1);
        app.wait_for(|picture| picture.pixel(175, 25) == RED);
    }
}

#[test]
fn windows_have_their_own_size() {
    let is_half = |picture: &Picture| {
        let half = picture.width() / 2;
        picture.pixel(half - 5, 10) == BLUE && picture.pixel(half + 5, 10) != BLUE
    };
    let mut app = open("Halves", 200, 100);
    app.wait_for(is_half);
    app.use_window(1);
    app.wait_for(|picture| picture.width() == 300 && is_half(picture));
    app.press_key(&[], Key::F11);
    app.wait_for(|picture| picture.width() > 300 && is_half(picture));
    app.use_window(0);
    let picture = app.wait_for(is_half);
    assert_eq!(picture.width(), 200);
}

#[test]
fn shows_alerts_in_the_window_in_use() {
    // Its backdrop makes everything darker.
    let has_alert = |picture: &Picture| {
        let [red, green, blue] = picture.pixel(5, 5);
        red.max(green).max(blue) < 200
    };
    let mut app = open("Alerting windows", 400, 300);
    app.use_window(1);
    app.wait_for(|picture| picture.pixel(5, 5) == WHITE);
    app.click(50, 50);
    app.wait_for(has_alert);
    app.use_window(0);
    app.wait_for(|picture| picture.pixel(5, 5) == WHITE);
    app.use_window(1);
    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| picture.pixel(5, 5) == GREEN);

    app.use_window(0);
    app.focus(true);
    app.click(50, 50);
    app.wait_for(has_alert);
    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| picture.pixel(5, 5) == GREEN);

    // The main window has it when the one it's for closes.
    app.use_window(1);
    app.wait_for(|picture| picture.pixel(5, 5) == GREEN);
    app.focus(true);
    app.click(350, 50);
    app.wait_until_closed();
    app.use_window(0);
    app.wait_for(has_alert);
}
