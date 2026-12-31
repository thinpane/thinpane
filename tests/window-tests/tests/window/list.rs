//! Checks lists, which only have the rows around those in view.

use std::time::Duration;

use thinpane_testing::{App, Key, Picture};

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
fn scrolls_by_pages() {
    let mut app = open("LongList", 250, 200);
    app.wait_for(|picture| shows_rows_from(picture, 0));
    for (held, key, first) in [
        (None, Key::PageDown, 9),
        (None, Key::Space, 18),
        (Some(Key::Shift), Key::Space, 9),
        (None, Key::PageUp, 0),
        (None, Key::End, 9990),
        (None, Key::Home, 0),
    ] {
        app.press_key(held.as_slice(), key);
        app.wait_for(|picture| shows_rows_from(picture, first));
    }
    app.hold_key(&[], Key::Down);
    // One step is two and a half rows.
    app.wait_for(|picture| row(picture, 50, 10) >= Some(10));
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

    // The last swipes can still be on their way.
    app.watch(Duration::from_millis(300), 60, |_| {}, |_| {});
    let column = |picture: &Picture| -> Vec<_> { (0..200).map(|y| row(picture, 50, y)).collect() };
    let before = app.wait_for(|picture| column(picture).iter().all(Option::is_some));
    app.click(125, 100);
    let after = app.wait_for(|picture| row(picture, 125, 100) == Some(1001));
    assert_eq!(column(&before), column(&after));

    app.move_mouse(50, 100);
    app.swipe(0.0, 10_000.0);
    app.wait_for(|picture| row(picture, 50, 199) == Some(1001));
}

/// LegendList moves an item without a size to say how far to scroll.
#[test]
fn legend_list_keeps_its_place() {
    let mut app = open("LegendMessages", 150, 200);
    app.wait_for(|picture| row(picture, 50, 199) == Some(1000));

    app.move_mouse(50, 100);
    app.swipe(0.0, -10_000.0);
    let column = |picture: &Picture| -> Vec<_> { (0..200).map(|y| row(picture, 50, y)).collect() };
    let before = app.wait_for(|picture| {
        row(picture, 50, 0) == Some(960) && column(picture).iter().all(Option::is_some)
    });
    app.click(125, 100);
    app.wait_for(|picture| row(picture, 125, 100) == Some(940));
    // The new ones are measured after they're first shown.
    let look = |picture: &Picture| assert_eq!(column(&before), column(picture));
    app.watch(Duration::from_secs(1), 60, |_| {}, look);

    app.move_mouse(50, 100);
    app.swipe(0.0, -10_000.0);
    app.wait_for(|picture| row(picture, 50, 0) == Some(940));
}

/// Which section's header is at a point.
fn header(picture: &Picture, x: u32, y: u32) -> Option<u32> {
    match picture.pixel(x, y) {
        [section, 100, 0] => Some(section.into()),
        _ => None,
    }
}

/// What's at a height in a list with sections of 120, each with a header and
/// five rows of 20.
#[derive(Debug, PartialEq)]
enum Item {
    Header(u32),
    Row(u32),
}

fn expected_item(scroll: u32, y: u32) -> Item {
    const SECTION: u32 = 120;
    const HEIGHT: u32 = 20;
    let section = scroll / SECTION;
    // The next header pushes the one at the top away.
    let pushed = (scroll % SECTION).saturating_sub(SECTION - HEIGHT);
    if y < HEIGHT - pushed {
        return Item::Header(section);
    }
    let y = scroll + y;
    match y % SECTION / HEIGHT {
        0 => Item::Header(y / SECTION),
        row => Item::Row(y / SECTION * 5 + row - 1),
    }
}

#[test]
fn headers_stick_in_every_frame() {
    let mut app = open("Sections", 100, 200);
    let looks_scrolled_by = |picture: &Picture, scroll: u32| {
        (0..200).all(|y| {
            let item = header(picture, 50, y)
                .map(Item::Header)
                .or_else(|| row(picture, 50, y).map(Item::Row));
            item == Some(expected_item(scroll, y))
        })
    };
    app.wait_for(|picture| looks_scrolled_by(picture, 0));

    app.move_mouse(50, 100);
    let mut scroll = 0;
    let mut has_stuck = false;
    app.watch(
        Duration::from_secs(4),
        60,
        |app| app.swipe(0.0, 7.0),
        |picture| {
            // It can be held back until there are more rows, and late frames make up
            // for the time.
            match (scroll..scroll + 500).find(|scroll| looks_scrolled_by(picture, *scroll)) {
                Some(new) => {
                    has_stuck |= new > 0;
                    scroll = new;
                }
                // The first header scrolls away until JavaScript has measured it.
                None => assert!(!has_stuck, "the picture after {scroll} is wrong"),
            }
        },
    );
    assert!(scroll > 1000);
}

#[test]
fn headers_stick_in_inverted_lists() {
    let mut app = open("InvertedSections", 100, 200);
    app.wait_for(|picture| header(picture, 50, 190) == Some(0));
    app.move_mouse(50, 100);
    // Once there's enough to scroll, the third header comes in and stays at the top.
    app.watch(Duration::from_millis(500), 60, |_| {}, |_| {});
    let is_at_top = |picture: &Picture| (0..20).all(|y| header(picture, 50, y) == Some(2));
    app.swipe(0.0, -70.0);
    app.wait_for(is_at_top);
    let scroll = |app: &mut App| app.swipe(0.0, -10.0);
    app.watch(Duration::from_millis(100), 60, scroll, |picture| {
        assert!(is_at_top(picture))
    });
}

#[test]
fn keys_scroll_inverted_lists_the_way_they_say() {
    let mut app = open("InvertedSections", 100, 200);
    app.wait_for(|picture| header(picture, 50, 190) == Some(0));
    // Once there's enough to scroll.
    app.watch(Duration::from_millis(500), 60, |_| {}, |_| {});
    app.press_key(&[], Key::Up);
    app.wait_for(|picture| header(picture, 50, 190) != Some(0));
    app.press_key(&[], Key::PageDown);
    app.wait_for(|picture| header(picture, 50, 190) == Some(0));
    app.press_key(&[], Key::Home);
    app.wait_for(|picture| header(picture, 50, 190) != Some(0));
    app.press_key(&[], Key::End);
    app.wait_for(|picture| header(picture, 50, 190) == Some(0));
}
