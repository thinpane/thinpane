//! Checks what `react-native-svg` draws with `@thinpane/svg`.

use crate::{assert_screenshot, assert_screenshot_when, open};

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn shapes() {
    assert_screenshot("Shapes", 500, 300);
}

#[test]
fn drawings() {
    assert_screenshot("Drawings", 500, 200);
}

#[test]
fn texts() {
    assert_screenshot("SvgTexts", 500, 100);
}

#[test]
fn images() {
    // Once the first one is there, which is another file, and the app knows how large the last is.
    assert_screenshot_when("SvgImages", 500, 100, |picture, scale| {
        let first = (30.0 * scale) as u32;
        picture.pixel(first, first) != WHITE && picture.pixel(1, 1) == BLUE
    });
}

#[test]
fn know_what_is_pressed() {
    let mut app = open("PressedShapes", 250, 100);
    app.wait_for(|picture| picture.pixel(125, 75) == WHITE);
    for (x, y, color) in [
        (25, 25, RED),
        // Only the corner of what's around it.
        (3, 3, [0, 0, 0]),
        (60, 25, [0, 255, 0]),
        // Through one that can't be pressed.
        (65, 25, [0, 255, 0]),
        (60, 5, [0, 0, 0]),
        (110, 25, BLUE),
        (140, 25, [0, 0, 0]),
        // In the hole of a letter.
        (164, 32, [255, 255, 0]),
        (192, 32, [0, 255, 255]),
        (225, 25, [255, 0, 255]),
    ] {
        app.click(x, y);
        app.wait_for(|picture| picture.pixel(125, 75) == color);
    }
}

#[test]
fn can_be_measured() {
    open("MeasuredShapes", 100, 100).wait_for(|picture| picture.pixel(50, 90) == BLUE);
}

#[test]
fn view_boxes() {
    assert_screenshot("ViewBoxes", 500, 100);
}

#[test]
fn icons() {
    // The last one loads what it shows.
    assert_screenshot_when("Icons", 280, 64, |picture, scale| {
        picture.pixel((248.0 * scale) as u32, picture.height() / 2) != WHITE
    });
}

#[test]
fn change() {
    let mut app = open("ChangingSvg", 100, 100);
    for (left, right) in [(RED, RED), (BLUE, BLUE), (BLUE, WHITE), (WHITE, WHITE)] {
        app.wait_for(|picture| picture.pixel(20, 50) == left && picture.pixel(80, 50) == right);
        app.click(50, 50);
    }
}

#[test]
fn show_what_they_can() {
    let mut app = open("WrongShapes", 100, 100);
    let picture = app.wait_for(|picture| picture.pixel(20, 20) == BLUE);
    assert_eq!(picture.pixel(80, 80), WHITE);
}
