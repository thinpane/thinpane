//! Checks how views scroll.

use std::time::Duration;

use thinpane_testing::{App, Key, Picture};

use crate::{assert_picture, open, wait};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const GRAY: [u8; 3] = [128, 128, 128];
const PURPLE: [u8; 3] = [170, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

#[test]
fn scrolls_with_a_wheel() {
    let mut app = open("Scrolling", 460, 240);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);

    // The inner one has 110 to go, and the outer one takes the rest.
    app.move_mouse(120, 100);
    app.turn_wheel(3);
    let mut last = None;
    // It takes much less, and the bars stay for longer.
    app.watch(
        Duration::from_millis(400),
        60,
        |_| {},
        |picture| last = Some(picture.clone()),
    );
    let picture = last.unwrap();
    assert_picture("ScrolledWithWheel", &picture);

    // The inner one isn't under the mouse any more, until the outer one is back.
    app.turn_wheel(-10);
    app.wait_for(|picture| picture.pixel(120, 120) == PURPLE);
    app.turn_wheel(-10);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);
}

#[test]
fn scrolls_with_a_touchpad() {
    let mut app = open("Scrolling", 460, 240);
    app.wait_for(|picture| picture.pixel(260, 100) == RED);

    app.move_mouse(340, 100);
    // As far as it goes, which is 270.
    app.swipe(260.0, 5.0);
    app.swipe(20.0, 5.0);
    let picture = app.wait_for(|picture| picture.pixel(400, 100) == GRAY);
    assert_picture("ScrolledWithTouchpad", &picture);

    app.click(400, 100);
    app.wait_for(|picture| picture.pixel(400, 100) == WHITE);
}

#[test]
fn stays_in_place_and_scrolls_when_told() {
    let mut app = open("History", 360, 240);
    // It starts in the middle of the second row.
    let picture = app.wait_for(|picture| picture.pixel(300, 100) == BLUE);
    let before: Vec<_> = (20..220).map(|y| picture.pixel(100, y)).collect();

    app.click(300, 100);
    let picture = app.wait_for(|picture| picture.pixel(300, 100) == GREEN);
    let after: Vec<_> = (20..220).map(|y| picture.pixel(100, y)).collect();
    assert_eq!(before, after);

    app.click(300, 100);
    app.wait_for(|picture| picture.pixel(100, 30) == GRAY && picture.pixel(300, 100) == BLUE);
}

#[test]
fn stays_pressed_when_the_app_scrolls() {
    let mut app = open("ScrolledByPress", 300, 240);
    app.wait_for(|picture| picture.pixel(100, 100) == RED);
    app.move_mouse(100, 100);
    // At once, and then over a few frames.
    for _ in 0..2 {
        app.press();
        app.wait_for(|picture| picture.pixel(100, 100) == BLUE);
        app.release();
        app.wait_for(|picture| picture.pixel(100, 100) == GREEN);
    }
}

#[test]
fn scrolls_with_keys() {
    const YELLOW: [u8; 3] = [255, 255, 0];
    let mut app = open("Scrolling", 460, 240);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);
    // It's the first one until something is pressed.
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(120, 50) == YELLOW);
    app.press_key(&[], Key::Home);
    app.wait_for(|picture| picture.pixel(120, 50) == RED);

    // First the inner one, and then the one around it.
    app.click(120, 50);
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(120, 120) == PURPLE);
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(120, 50) == YELLOW);

    app.click(340, 100);
    let picture = app.wait_for(|picture| picture.pixel(260, 100) == RED);
    let second = picture.pixel(310, 100);
    app.press_key(&[], Key::Right);
    let picture = app.wait_for(|picture| picture.pixel(260, 100) == second);
    assert_eq!(picture.pixel(120, 50), YELLOW);
    app.press_key(&[], Key::PageDown);
    app.press_key(&[], Key::PageDown);
    app.wait_for(|picture| picture.pixel(400, 100) == GRAY);
}

/// Whether there's a scrollbar in the rows of `Scrollbars` at a height.
fn has_bar(picture: &Picture, y: u32) -> bool {
    picture.pixel(105, y) != picture.pixel(50, y)
}

#[test]
fn shows_scrollbars_while_they_are_used() {
    let mut app = open("Scrollbars", 460, 240);
    let before = app.wait_for(|picture| picture.pixel(50, 40) == RED);
    assert!(!has_bar(&before, 40));
    app.move_mouse(50, 100);
    app.wait_for(|picture| has_bar(picture, 40));
    // They look like nothing was there once they're gone.
    app.wait_for(|picture| picture.difference(&before, 0).is_none());

    app.turn_wheel(1);
    app.wait_for(|picture| has_bar(picture, 70));
    app.wait_for(|picture| !has_bar(picture, 70));
    app.click(280, 100);
    app.wait_for(|picture| has_bar(picture, 70));

    app.move_mouse(420, 100);
    let picture = app.wait_for(|picture| picture.pixel(435, 40) != picture.pixel(435, 200));
    assert_picture("Scrollbars", &picture);
}

/// A `scrollTo` and a click of the wheel, which both take a few frames and then stop.
#[test]
fn moves_smoothly() {
    let mut app = open("Glides", 100, 200);
    app.wait_for(|picture| picture.pixel(50, 10) == [253; 3]);
    app.move_mouse(50, 10);
    // The rows get darker, so this is how far it scrolled.
    let mut follow = |act: &dyn Fn(&mut App)| {
        let mut act = Some(act);
        let mut places = Vec::new();
        let duration = Duration::from_millis(600);
        let look = |picture: &Picture| places.push(255 - picture.pixel(50, 10)[0]);
        app.watch(
            duration,
            60,
            |app| act.take().into_iter().for_each(|act| act(app)),
            look,
        );
        places.dedup();
        assert!(places.is_sorted(), "{places:?}");
        (places.len(), places[places.len() - 1])
    };
    let (steps, end) = follow(&|app| app.click(50, 10));
    // Rows are 4 high, and two are above the mouse.
    assert_eq!(end, 102);
    assert!(steps > 8, "{steps}");
    let (steps, end) = follow(&|app| app.turn_wheel(1));
    assert_eq!(end, 115);
    assert!((3..12).contains(&steps), "{steps}");

    // The app hears when each ends.
    app.wait_for(|picture| picture.pixel(95, 199) == GREEN);
}

#[test]
fn goes_on_after_a_swipe() {
    let mut app = open("Glides", 100, 200);
    app.wait_for(|picture| picture.pixel(50, 10) == [253; 3]);
    app.move_mouse(50, 10);
    // How far it scrolled in each frame, as in the test above.
    let mut swipe = |duration: u64, stops_at: usize| {
        let mut places = Vec::new();
        let mut frame = 0;
        app.watch(
            Duration::from_millis(duration),
            60,
            |app| {
                frame += 1;
                if frame <= 6 {
                    app.move_fingers(0.0, 8.0);
                } else if frame == 7 {
                    app.lift_fingers();
                } else if frame == stops_at {
                    app.click(50, 10);
                }
            },
            |picture| places.push(255 - picture.pixel(50, 10)[0]),
        );
        assert!(places.is_sorted(), "{places:?}");
        places
    };
    // The fingers move it by 12 rows, and then it goes on for about 60 at 480 a second, or
    // fewer on a busy computer, where the end arrives late.
    let places = swipe(3500, 0);
    let end = places[places.len() - 1];
    assert!((20..90).contains(&end), "{places:?}");
    // It gets slower.
    assert!(
        places[40] - places[10] > places[70] - places[40],
        "{places:?}"
    );

    // A click stops it, and isn't for the rows, which would scroll to number 100.
    let places = swipe(1200, 20);
    let caught = places[places.len() - 1];
    assert!(caught > end + 6 && caught < end + 50, "{places:?}");
    assert_eq!(places[25], caught, "{places:?}");
    // The app heard when each ended.
    app.wait_for(|picture| picture.pixel(95, 199) == GREEN);
}

#[test]
fn stops_at_pages_and_items() {
    let mut app = open("Pages", 460, 240);
    app.wait_for(|picture| picture.pixel(60, 120) == RED);
    // What it looks like once nothing moves any more.
    let settle = |app: &mut App| {
        let mut last = None;
        app.watch(
            Duration::from_millis(1200),
            60,
            |_| {},
            |picture| last = Some(picture.clone()),
        );
        last.unwrap()
    };
    let is_page = |picture: &Picture, color| {
        picture.pixel(60, 21) == color && picture.pixel(60, 218) == color
    };
    let orange = [255, 170, 0];

    // One click of the wheel is enough, and so is a short swipe that's fast.
    app.move_mouse(60, 120);
    app.turn_wheel(1);
    let picture = settle(&mut app);
    assert!(is_page(&picture, orange));
    app.wait_for(|picture| (300..460).any(|x| picture.pixel(x, 21) == GREEN));
    let mut frame = 0;
    app.watch(
        Duration::from_millis(200),
        60,
        |app| {
            frame += 1;
            match frame {
                1..=5 => app.move_fingers(0.0, -8.0),
                6 => app.lift_fingers(),
                _ => {}
            }
        },
        |_| {},
    );
    let picture = settle(&mut app);
    assert!(is_page(&picture, RED));
    // Fingers that stop go to the nearest one.
    app.swipe(0.0, 90.0);
    let picture = settle(&mut app);
    assert!(is_page(&picture, RED));
    app.swipe(0.0, 110.0);
    let picture = settle(&mut app);
    assert!(is_page(&picture, orange));

    // Those are 80 wide, and the second one is in the middle after 7.5.
    app.move_mouse(240, 120);
    app.swipe(25.0, 0.0);
    let picture = settle(&mut app);
    assert_picture("SnappedItem", &picture);
    app.press_key(&[], Key::End);
    app.wait_for(|picture| picture.pixel(330, 120) == PURPLE || picture.pixel(60, 120) == PURPLE);
}

#[test]
fn drags_scrollbars() {
    let mut app = open("Scrollbars", 460, 240);
    app.wait_for(|picture| picture.pixel(50, 40) == RED);
    app.move_mouse(50, 100);
    app.wait_for(|picture| has_bar(picture, 40));
    app.move_mouse(105, 60);
    // It gets wider, with a stripe behind it.
    app.wait_for(|picture| has_bar(picture, 200));
    let measured = app.measure(Duration::from_millis(1500), 60, |_| {});
    assert_eq!(measured.frames, 0);
    app.press();
    app.move_mouse(105, 80);
    // By twice as far, and then to the end, also far away from it.
    let picture = app.wait_for(|picture| picture.pixel(50, 40) != RED || !has_bar(picture, 30));
    assert_picture("DraggedScrollbar", &picture);
    app.move_mouse(300, 235);
    app.wait_for(|picture| picture.pixel(50, 200) == PURPLE);
    app.release();

    // A press next to it scrolls by a page, and none is for the rows.
    app.move_mouse(105, 30);
    app.wait_for(|picture| has_bar(picture, 30));
    app.click(105, 30);
    let picture = app.wait_for(|picture| picture.pixel(50, 200) != PURPLE);
    assert_ne!(picture.pixel(50, 40), RED);
    app.click(105, 30);
    app.wait_for(|picture| picture.pixel(50, 40) == RED);
    app.click(50, 40);
    app.wait_for(|picture| picture.pixel(50, 40) == WHITE);

    // The other way around, and in a field.
    app.move_mouse(215, 180);
    app.press();
    app.move_mouse(215, 30);
    app.wait_for(|picture| picture.pixel(160, 40) == PURPLE);
    app.release();
    app.move_mouse(420, 50);
    let before = app.wait_for(|picture| picture.pixel(435, 40) != picture.pixel(435, 200));
    app.move_mouse(434, 40);
    app.press();
    app.move_mouse(434, 200);
    app.release();
    let has_moved = |picture: &Picture| {
        (330..400).any(|x| (25..215).any(|y| picture.pixel(x, y) != before.pixel(x, y)))
    };
    app.wait_for(has_moved);
}

/// The circle is around the middle of the first row.
#[test]
fn pulls_to_refresh_with_a_touchpad() {
    let mut app = open("Pulled", 100, 220);
    let has_circle = |picture: &Picture| picture.pixel(50, 14) == WHITE;
    let has_none = |picture: &Picture| (0..60).all(|y| picture.pixel(50, y) == RED);
    let refreshes = |count: u32| {
        move |picture: &Picture| {
            let is_blue = |index: u32| picture.pixel(index * 20 + 10, 210) == BLUE;
            (0..count).all(is_blue) && !is_blue(count)
        }
    };
    app.wait_for(has_none);
    app.move_mouse(50, 100);

    // Not far enough.
    app.move_fingers(0.0, -60.0);
    app.wait_for(|picture| !has_none(picture));
    app.lift_fingers();
    app.wait_for(has_none);
    // Back and forth, which scrolls nothing.
    app.move_fingers(0.0, -160.0);
    app.wait_for(has_circle);
    app.move_fingers(0.0, 300.0);
    app.wait_for(has_none);
    app.lift_fingers();
    // Mostly to the side, and with the wheel.
    app.swipe(-200.0, -150.0);
    app.turn_wheel(-10);
    wait(&mut app, 200);
    let picture = app.wait_for(has_none);
    assert!(refreshes(0)(&picture));

    for count in 1..=2 {
        app.move_fingers(0.0, -20.0);
        app.move_fingers(0.0, -140.0);
        let picture = app.wait_for(has_circle);
        assert!(refreshes(count - 1)(&picture));
        app.lift_fingers();
        // It stays until the app is done, and pulling again does nothing.
        app.wait_for(refreshes(count));
        wait(&mut app, 200);
        app.swipe(0.0, -200.0);
        wait(&mut app, 200);
        let picture = app.wait_for(refreshes(count));
        assert!(has_circle(&picture));
        app.click(90, 210);
        app.move_mouse(50, 100);
        app.wait_for(has_none);
    }

    // Lower in the list, a swipe only scrolls back to the start.
    app.move_fingers(0.0, 30.0);
    app.lift_fingers();
    app.wait_for(|picture| picture.pixel(50, 40) != RED);
    wait(&mut app, 500);
    app.move_fingers(0.0, -100.0);
    app.move_fingers(0.0, -200.0);
    app.lift_fingers();
    app.wait_for(has_none);
    wait(&mut app, 200);
    let picture = app.wait_for(has_none);
    assert!(refreshes(2)(&picture));
}

#[test]
fn shows_that_it_refreshes() {
    const DARK: [u8; 3] = [32, 32, 32];
    let mut app = open("Refreshing", 300, 200);
    app.wait_for(|picture| picture.pixel(40, 28) == RED && picture.pixel(255, 66) != WHITE);

    // The second doesn't want to be pulled.
    app.move_mouse(145, 100);
    app.swipe(0.0, -160.0);
    let stays = |picture: &Picture| assert_eq!(picture.pixel(145, 28), RED);
    app.watch(Duration::from_millis(200), 60, |_| {}, stays);

    // Between each circle's edge and its ring, and in the ring's middle.
    app.click(40, 80);
    let has_circles = |picture: &Picture| {
        [(40, 14, WHITE), (40, 28, WHITE), (255, 44, DARK)]
            .iter()
            .all(|(x, y, color)| picture.pixel(*x, *y) == *color)
    };
    let picture = app.wait_for(has_circles);
    // The second has none, and its ring is in the app's color. It turns.
    assert_eq!(picture.pixel(145, 14), RED);
    app.wait_for(|picture| picture.pixel(136, 28) == WHITE);
    app.wait_for(|picture| picture.pixel(136, 28) == RED);

    // They stay while the content scrolls, and presses go through them.
    app.move_mouse(40, 100);
    app.turn_wheel(10);
    let picture = app.wait_for(|picture| picture.pixel(5, 190) == PURPLE);
    assert!(has_circles(&picture));
    app.click(40, 28);
    app.wait_for(|picture| picture.pixel(40, 28) != WHITE && picture.pixel(255, 66) != DARK);
    app.measure(Duration::from_millis(2000), 60, |_| {});
    let measured = app.measure(Duration::from_millis(500), 60, |_| {});
    assert_eq!(measured.frames, 0);
}
