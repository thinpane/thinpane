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
