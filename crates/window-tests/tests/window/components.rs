//! Checks native components of the app's own.

use std::time::Duration;

use thinpane_testing::Picture;

use crate::open;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];
const WHITE: [u8; 3] = [255, 255, 255];

/// The colors in a row, each once for as long as it goes on.
fn row(picture: &Picture, y: u32) -> Vec<([u8; 3], u32)> {
    let mut colors: Vec<([u8; 3], u32)> = Vec::new();
    for x in 0..picture.width() {
        let color = picture.pixel(x, y);
        match colors.last_mut() {
            Some((last, count)) if *last == color => *count += 1,
            _ => colors.push((color, 1)),
        }
    }
    colors
}

#[test]
fn draw_what_is_in_them() {
    let mut app = open("Plots", 120, 120);
    let first = [
        (GREEN, 10),
        (RED, 20),
        (BLUE, 40),
        (YELLOW, 30),
        (WHITE, 20),
    ];
    let picture = app.wait_for(|picture| row(picture, 20) == first);
    // The second is as round as its style says, and what isn't in one isn't shown.
    assert_eq!(picture.pixel(1, 41), WHITE);
    assert_ne!(picture.pixel(20, 60), WHITE);
    assert_eq!(row(&picture, 90), [(WHITE, 120)]);

    for expected in [
        &[
            (GREEN, 10),
            (BLUE, 40),
            (RED, 20),
            (YELLOW, 30),
            (WHITE, 20),
        ][..],
        &[(BLUE, 40), (RED, 20), (YELLOW, 40), (WHITE, 20)],
        // They don't reach out of it.
        &[(BLUE, 30), (WHITE, 90)],
        &[(YELLOW, 30), (WHITE, 90)],
    ] {
        app.click(100, 100);
        app.wait_for(|picture| row(picture, 20) == expected);
    }
}

#[test]
fn can_be_animated() {
    let mut app = open("GrowingDot", 100, 100);
    app.wait_for(|picture| row(picture, 50) == [(BLUE, 20), (WHITE, 80)]);
    app.click(80, 80);
    app.wait_for(|picture| row(picture, 50) == [(BLUE, 40), (WHITE, 60)]);
}

#[test]
fn fade_with_the_modal_around_them() {
    let mut app = open("FadingPlot", 100, 100);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    // It goes through every shade, though the app has removed it.
    let mut shades = Vec::new();
    app.watch(
        Duration::from_millis(500),
        60,
        |_| {},
        |picture| shades.push(picture.pixel(50, 50)[0]),
    );
    assert!(
        shades.iter().any(|shade| (30..220).contains(shade)),
        "{shades:?}"
    );
    assert_eq!(shades.last(), Some(&255));
}
