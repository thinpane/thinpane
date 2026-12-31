//! Checks modals, which cover the rest of the window.

use std::time::Duration;

use thinpane_testing::{App, Key, Picture};

use crate::{assert_picture, open, wait};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const CYAN: [u8; 3] = [0, 255, 255];

/// Where the backdrop is, and in its middle the buttons of the first modal.
const BACKDROP: (u32, u32) = (250, 190);
const FIRST: (u32, u32) = (100, 75);
const SECOND: (u32, u32) = (100, 125);

fn is(picture: &Picture, (x, y): (u32, u32), color: [u8; 3]) -> bool {
    picture.pixel(x, y) == color
}

/// The modal in front doesn't darken it.
fn is_closed(picture: &Picture) -> bool {
    is(picture, BACKDROP, WHITE)
}

fn open_first(app: &mut App) -> Picture {
    app.wait_for(|picture| is(picture, (50, 25), RED));
    app.press_key(&[], Key::Tab);
    app.wait_for(|picture| is(picture, (50, 25), GREEN));
    app.press_key(&[], Key::Enter);
    // The button behind loses the focus.
    app.wait_for(|picture| is(picture, SECOND, RED) && is(picture, (50, 25), [127, 0, 0]))
}

#[test]
fn covers_the_window() {
    let mut app = open("Modals", 300, 200);
    let picture = open_first(&mut app);
    assert_picture("Modal", &picture);

    // The mouse doesn't get to what's behind.
    app.move_mouse(BACKDROP.0, BACKDROP.1);
    app.turn_wheel(3);
    app.click(50, 25);
    app.press_key(&[], Key::Escape);
    // The button has the focus again, and neither moved nor heard of Escape.
    app.wait_for(|picture| is_closed(picture) && is(picture, (50, 25), GREEN));
    app.press_key(&[], Key::Escape);
    app.wait_for(|picture| is(picture, BACKDROP, BLUE));
}

#[test]
fn keeps_the_keyboard() {
    let mut app = open("Modals", 300, 200);
    open_first(&mut app);
    let focused = |app: &mut App, on, off| {
        app.press_key(&[], Key::Tab);
        app.wait_for(|picture| is(picture, on, GREEN) && is(picture, off, RED));
    };
    focused(&mut app, FIRST, SECOND);
    focused(&mut app, SECOND, FIRST);
    focused(&mut app, FIRST, SECOND);

    // The other opens in front of it, and hides it.
    app.press_key(&[], Key::Enter);
    let picture = app.wait_for(|picture| is(picture, BACKDROP, CYAN));
    assert!(is(&picture, (50, 25), RED));
    assert!(is(&picture, SECOND, CYAN));
    app.press_key(&[], Key::Escape);
    app.wait_for(|picture| is(picture, FIRST, GREEN) && is(picture, SECOND, RED));

    // Both can close at once.
    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| is(picture, BACKDROP, CYAN));
    app.click(50, 25);
    app.wait_for(|picture| is(picture, BACKDROP, BLUE) && is(picture, (50, 25), GREEN));
}

/// What's seen in the window's middle column while a modal opens and then closes.
fn watch(name: &str) -> [Vec<Picture>; 2] {
    let mut app = open(name, 100, 100);
    app.wait_for(|picture| is(picture, (50, 50), RED));
    [BLUE, RED].map(|end| {
        app.click(50, 50);
        let mut pictures = Vec::new();
        app.watch(
            Duration::from_millis(600),
            60,
            |_| {},
            |picture| pictures.push(picture.clone()),
        );
        assert!(is(pictures.last().unwrap(), (50, 1), end));
        assert!(is(pictures.last().unwrap(), (50, 98), end));
        let measured = app.measure(Duration::from_millis(300), 60, |_| {});
        assert_eq!(measured.frames, 0);
        pictures
    })
}

#[test]
fn fades() {
    for pictures in watch("FadingModal") {
        let is_between = |picture: &Picture| {
            let [red, _, blue] = picture.pixel(50, 50);
            red > 20 && blue > 20 && picture.pixel(50, 98) == [red, 0, blue]
        };
        assert!(pictures.iter().any(is_between));
    }
}

#[test]
fn blurs_what_is_behind() {
    let mut app = open("BlurringModal", 100, 100);
    // How much blue there is just left of the middle.
    let blue = |picture: &Picture| picture.pixel(45, 50)[2];
    app.wait_for(|picture| is(picture, (45, 50), RED));
    for is_opening in [true, false] {
        app.click(20, 50);
        let mut seen = Vec::new();
        let look = |picture: &Picture| {
            // It's the same up to the edges of the window.
            assert!(picture.pixel(45, 0)[2].abs_diff(blue(picture)) <= 2);
            seen.push(blue(picture));
        };
        app.watch(Duration::from_millis(600), 60, |_| {}, look);
        if !is_opening {
            seen.reverse();
        }
        let end = *seen.last().unwrap();
        assert!((70..127).contains(&end), "{seen:?}");
        assert_eq!(seen[0], 0);
        // Little by little.
        assert!(seen.is_sorted(), "{seen:?}");
        assert!(
            seen.iter().any(|blue| (5..end - 5).contains(blue)),
            "{seen:?}"
        );
    }
}

#[test]
fn slides() {
    for pictures in watch("SlidingModal") {
        let is_between =
            |picture: &Picture| is(picture, (50, 1), RED) && is(picture, (50, 98), BLUE);
        assert!(pictures.iter().any(is_between));
    }
}

#[test]
fn leaves_nothing_behind() {
    // It closes before it's open, while something out of view moves.
    let mut app = open("FlashingModal", 100, 100);
    app.wait_for(|picture| is(picture, (50, 50), RED));
    app.measure(Duration::from_millis(800), 60, |_| {});
    app.click(50, 50);
    app.wait_for(|picture| !is(picture, (50, 50), RED));
    app.wait_for(|picture| is(picture, (50, 50), RED));
}

#[test]
fn alerts() {
    for (index, name) in [
        (1, "Alert"),
        (2, "DarkAlert"),
        (3, "Prompt"),
        (6, "LongAlert"),
    ] {
        let mut app = open("Alerts", 400, 260);
        // Its button and the next are different.
        let y = index * 20 + 10;
        app.wait_for(|picture| picture.pixel(5, y) != picture.pixel(5, y + 20));
        app.click(5, y);
        // It fades in. Without the keyboard, no text cursor blinks.
        app.measure(Duration::from_millis(300), 60, |_| {});
        app.focus(false);
        let mut last = None;
        app.watch(
            Duration::from_millis(300),
            60,
            |_| {},
            |picture| last = Some(picture.clone()),
        );
        assert_picture(name, &last.unwrap());
    }
}

/// Behind both, the window stays as dark as it is.
#[test]
fn shows_the_next_alert_in_place() {
    let mut app = open("Alerts", 400, 260);
    let behind = |picture: &Picture| picture.pixel(5, 10)[0];
    app.wait_for(|picture| behind(picture) == 255);
    app.click(5, 110);
    wait(&mut app, 300);
    let first = app.wait_for(|picture| behind(picture) == 153);

    let mut pictures = Vec::new();
    app.press_key(&[], Key::Enter);
    let look = |picture: &Picture| pictures.push(picture.clone());
    app.watch(Duration::from_millis(400), 60, |_| {}, look);
    let shades: Vec<_> = pictures.iter().map(behind).collect();
    assert!(shades.iter().all(|shade| *shade == 153), "{shades:?}");
    assert!(pictures.last() != Some(&first), "it's the same alert");

    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| behind(picture) == 255);
}

#[test]
fn focuses_what_is_behind_an_alert() {
    let mut app = open("FocusBehindAlert", 400, 260);
    let corner = (395, 255);
    app.wait_for(|picture| is(picture, corner, RED));
    app.click(5, 10);
    app.wait_for(|picture| is(picture, corner, [153, 0, 0]));
    app.press_key(&[], Key::Enter);
    app.wait_for(|picture| is(picture, corner, GREEN));

    // The app can still take the focus away and give it back.
    app.click(5, 30);
    app.wait_for(|picture| is(picture, corner, RED));
    app.click(5, 50);
    app.wait_for(|picture| is(picture, corner, GREEN));
}
