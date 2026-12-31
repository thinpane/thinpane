//! Checks libraries that apps use a lot, and that have native code on phones.

use thinpane_testing::App;

use crate::open;

const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];

#[test]
fn has_no_unsafe_areas() {
    let mut app = open("SafeArea", 250, 100);
    // It never leaves the app out first.
    let first = app.wait_for(|picture| picture.pixel(0, 0) == YELLOW);
    assert_eq!(first.pixel(50, 0), BLUE);
    // Until where it's blue from 50 on.
    let shows = |app: &mut App, width, end| {
        app.wait_for(|picture| {
            let bottom = picture.height() - 1;
            picture.width() == width
                && picture.pixel(49, 0) == YELLOW
                && picture.pixel(50, 0) == BLUE
                && picture.pixel(end - 1, bottom) == BLUE
                && picture.pixel(end, bottom) == YELLOW
        });
    };
    shows(&mut app, 250, 150);
    app.maximize(true);
    shows(&mut app, 400, 225);
}
