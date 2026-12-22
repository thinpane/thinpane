//! Checks lists, which only have the rows around those in view.

use std::time::Duration;

use test_compositor::{App, Picture};

use crate::open;

/// Which row is at a point, from its color.
fn row(picture: &Picture, x: u32, y: u32) -> Option<u32> {
    let [low, high, 200] = picture.pixel(x, y) else {
        return None;
    };
    Some(u32::from(high) * 256 + u32::from(low))
}

/// Whether rows of 20 fill the window, from `first` on.
fn shows_rows_from(picture: &Picture, first: u32) -> bool {
    (0..10).all(|index| row(picture, 50, index * 20 + 10) == Some(first + index))
}

#[test]
fn shows_rows_wherever_it_is_scrolled() {
    let mut app = open("LongList", 250, 200);
    app.wait_for(|picture| shows_rows_from(picture, 0));

    app.move_mouse(50, 100);
    app.swipe(0.0, 600.0);
    app.wait_for(|picture| shows_rows_from(picture, 30));
    app.swipe(0.0, 100_000.0);
    // The list also knows what's visible.
    app.wait_for(|picture| shows_rows_from(picture, 5030) && row(picture, 225, 100) == Some(5030));
    app.swipe(0.0, -200_000.0);
    app.wait_for(|picture| shows_rows_from(picture, 0));
}

#[test]
fn scrolls_to_rows() {
    let mut app = open("LongList", 250, 200);
    app.wait_for(|picture| shows_rows_from(picture, 0));
    app.click(125, 100);
    // Half a row is cut off, since the one asked for is in the middle.
    app.wait_for(|picture| {
        row(picture, 50, 100) == Some(5000) && row(picture, 50, 5) == Some(4995)
    });
    app.click(175, 100);
    app.wait_for(|picture| shows_rows_from(picture, 9990));
}

#[test]
fn chats_grow_at_both_ends() {
    let mut app = open("Messages", 150, 200);
    app.wait_for(|picture| row(picture, 50, 199) == Some(1000));

    // Past the first 20 messages, which are 600 high.
    app.move_mouse(50, 100);
    let scroll = |app: &mut App| app.swipe(0.0, -20.0);
    app.watch(Duration::from_secs(1), 60, scroll, |_| {});
    app.wait_for(|picture| row(picture, 50, 0).is_some_and(|row| row < 980));

    let column = |picture: &Picture| -> Vec<_> { (0..200).map(|y| row(picture, 50, y)).collect() };
    let before = app.wait_for(|picture| column(picture).iter().all(Option::is_some));
    app.click(125, 100);
    let after = app.wait_for(|picture| row(picture, 125, 100) == Some(1001));
    assert_eq!(column(&before), column(&after));

    app.move_mouse(50, 100);
    app.swipe(0.0, 10_000.0);
    app.wait_for(|picture| row(picture, 50, 199) == Some(1001));
}
