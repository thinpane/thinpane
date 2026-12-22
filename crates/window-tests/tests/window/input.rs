//! Checks how views respond to the mouse.

use crate::open;

const WHITE: [u8; 3] = [255, 255, 255];
const PRESSED: [u8; 3] = [0, 255, 0];

#[test]
fn clicks_miss_what_is_cut_off() {
    let mut app = open("ClippedButton", 300, 100);
    app.wait_for(|picture| picture.pixel(50, 50) == WHITE);

    // The front button would be here if it weren't cut off.
    app.click(150, 50);
    let picture = app.wait_for(|picture| picture.pixel(150, 50) == PRESSED);
    assert_eq!(picture.pixel(50, 50), WHITE);

    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == PRESSED);
}
