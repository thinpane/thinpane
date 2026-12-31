//! Checks how text that isn't in a field is selected and copied. The text has 9 lines that
//! are 25 tall, of which the first ones show, and the second is a link.

use std::{ops::Range, time::Duration};

use thinpane_testing::{App, Board, Key, Picture};

use crate::{assert_picture, open};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

const TEXT: &str = "one two  three\nlink to press\nfour\nfive\nsix\nseven\neight\nnine\nten";

fn start() -> App {
    let mut app = open("SelectableText", 200, 200);
    app.wait_for(|picture| bar(picture) == RED);
    app
}

fn bar(picture: &Picture) -> [u8; 3] {
    picture.pixel(100, 125)
}

fn select(app: &mut App, from: (u32, u32), to: (u32, u32)) {
    app.move_mouse(from.0, from.1);
    app.press();
    app.move_mouse(to.0, to.1);
    app.release();
}

fn copied(app: &mut App) -> String {
    app.press_key(&[Key::Ctrl], Key::C);
    app.wait_for_offer(Board::Clipboard)
}

#[test]
fn selects_and_copies() {
    let mut app = start();
    app.move_mouse(100, 15);
    app.wait_for_cursor(Some("text"));
    app.move_mouse(10, 160);
    app.wait_for_cursor(Some("default"));

    // A line has a view, which isn't copied.
    select(&mut app, (1, 15), (199, 15));
    assert_eq!(app.wait_for_offer(Board::Selection), "one two  three");
    assert_eq!(copied(&mut app), "one two  three");

    // A word, then a line, and then up to where it's clicked with Shift.
    app.click(15, 65);
    app.click(15, 65);
    assert_eq!(copied(&mut app), "four");
    app.click(15, 65);
    assert_eq!(copied(&mut app), "four");
    app.click(1, 40);
    app.click_holding(Key::Shift, 1, 65);
    assert_eq!(copied(&mut app), "link to press\n");

    app.press_key(&[Key::Shift], Key::Right);
    assert_eq!(copied(&mut app), "link to press\nf");
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), TEXT);
}

#[test]
fn shows_what_is_selected() {
    let mut app = start();
    select(&mut app, (15, 15), (40, 65));
    let picture = app.wait_for(|picture| picture.pixel(6, 57) != [255; 3]);
    assert_picture("SelectedText", &picture);
    // Pressing anything else ends it.
    app.click(100, 125);
    app.wait_for(|picture| picture.pixel(150, 15) == [255; 3] && picture.pixel(60, 31) == [255; 3]);
}

#[test]
fn presses_links_only_without_selecting() {
    let mut app = start();
    select(&mut app, (15, 40), (60, 40));
    app.wait_for_offer(Board::Selection);
    // A hand isn't always steady.
    app.move_mouse(30, 40);
    app.press();
    app.move_mouse(32, 40);
    let picture = app.wait_for(|picture| picture.pixel(60, 31) == [255; 3]);
    assert_eq!(bar(&picture), RED);
    app.release();
    app.wait_for(|picture| bar(picture) == GREEN);
}

/// It takes much less.
fn wait_for_scrolling(app: &mut App) {
    app.measure(Duration::from_millis(400), 60, |_| {});
}

#[test]
fn scrolls_while_selecting() {
    let mut app = start();
    app.move_mouse(1, 40);
    app.press();
    app.move_mouse(1, 65);
    app.turn_wheel(5);
    wait_for_scrolling(&mut app);
    // The text ends above the mouse then.
    app.move_mouse(199, 90);
    app.release();
    assert_eq!(copied(&mut app), TEXT.split_once('\n').unwrap().1);

    // Holding the mouse out of the view scrolls too.
    app.turn_wheel(-5);
    wait_for_scrolling(&mut app);
    app.move_mouse(1, 15);
    app.press();
    app.move_mouse(199, 130);
    wait_for_scrolling(&mut app);
    app.release();
    assert_eq!(copied(&mut app), TEXT);
}

#[test]
fn leaves_the_keyboard_to_fields() {
    let mut app = start();
    select(&mut app, (1, 15), (199, 15));
    assert_eq!(copied(&mut app), "one two  three");
    app.click(150, 187);
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), "field");
    app.click(15, 65);
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), TEXT);
}

#[test]
fn has_a_menu() {
    let mut app = start();
    let pick = |app: &mut App, index| {
        app.right_click(20, 15);
        app.click(50, 35 + index * 28);
    };
    const COPY: u32 = 0;
    const SELECT_ALL: u32 = 1;
    app.click(15, 65);
    app.click(15, 65);
    assert_eq!(app.wait_for_offer(Board::Selection), "four");
    app.right_click(15, 65);
    app.move_mouse(60, 85);
    let mut last = None;
    app.watch(
        Duration::from_millis(300),
        60,
        |_| {},
        |picture| last = Some(picture.clone()),
    );
    assert_picture("TextMenu", &last.unwrap());
    app.click(60, 85);
    assert_eq!(app.wait_for_offer(Board::Clipboard), "four");

    // Next to it, nothing is selected any more.
    pick(&mut app, SELECT_ALL);
    pick(&mut app, COPY);
    assert_eq!(app.wait_for_offer(Board::Clipboard), TEXT);

    // Other text has none, so this closes nothing and the link is pressed.
    app.right_click(20, 160);
    app.click(40, 40);
    app.wait_for(|picture| bar(picture) == GREEN);
}

const ALL: &str = "first line\n\nthird line\nleft\tright\nlast words";

/// In the rows of `SelectionAreas`.
const BUTTON: (u32, u32) = (50, 112);
const HANDLE: (u32, u32) = (150, 112);

fn start_areas() -> App {
    let mut app = open("SelectionAreas", 250, 225);
    app.wait_for(|picture| picture.pixel(BUTTON.0, BUTTON.1) == RED);
    app
}

#[test]
fn selects_across_texts() {
    let mut app = start_areas();
    select(&mut app, (31, 12), (249, 137));
    assert_eq!(app.wait_for_offer(Board::Selection), ALL);
    assert_eq!(copied(&mut app), ALL);
    let picture = app.wait_for(|picture| picture.pixel(32, 2) != [255; 3]);
    assert_picture("SelectedTexts", &picture);
    app.right_click(60, 62);
    app.click(90, 82);
    assert_eq!(app.wait_for_offer(Board::Clipboard), ALL);

    // From a line's number up to the blank space under everything, and the other way.
    select(&mut app, (5, 12), (100, 165));
    assert_eq!(copied(&mut app), ALL);
    select(&mut app, (100, 165), (5, 62));
    assert_eq!(copied(&mut app), "third line\nleft\tright\nlast words");
    app.click_holding(Key::Shift, 5, 12);
    assert_eq!(copied(&mut app), ALL);

    // Whole words.
    app.click(40, 12);
    app.move_mouse(40, 12);
    app.press();
    app.move_mouse(40, 62);
    app.release();
    assert_eq!(copied(&mut app), "first line\n\nthird");

    app.click(200, 165);
    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), ALL);

    // With the keyboard, from the end of the first line.
    app.click(200, 12);
    for _ in 0..3 {
        app.press_key(&[Key::Shift], Key::Right);
    }
    assert_eq!(copied(&mut app), "\n\nt");
}

#[test]
fn stays_in_its_area() {
    let mut app = start_areas();
    select(&mut app, (31, 62), (249, 220));
    assert_eq!(copied(&mut app), "third line\nleft\tright\nlast words");
    // Without one, it's one text at a time.
    select(&mut app, (1, 187), (249, 220));
    assert_eq!(copied(&mut app), "outside");
}

#[test]
fn leaves_presses_to_what_is_in_the_area() {
    let mut app = start_areas();
    select(&mut app, (31, 12), (249, 12));
    assert_eq!(copied(&mut app), "first line");
    let blank = |picture: &Picture| picture.pixel(32, 2) == [255; 3];
    let handle = |picture: &Picture| picture.pixel(HANDLE.0, HANDLE.1);
    app.move_mouse(HANDLE.0, HANDLE.1);
    app.press();
    app.wait_for(|picture| handle(picture) == [0, 0, 255]);
    app.move_mouse(150, 62);
    app.release();
    let picture = app.wait_for(|picture| handle(picture) == GREEN);
    assert!(blank(&picture) && picture.pixel(32, 52) == [255; 3]);
    select(&mut app, BUTTON, (55, 112));
    let picture = app.wait_for(|picture| picture.pixel(BUTTON.0, BUTTON.1) == GREEN);
    assert!(blank(&picture));
}

fn start_list(name: &str) -> App {
    let mut app = open(name, 300, 200);
    // Once it has rows.
    app.wait_for(|picture| (60..100).any(|x| picture.pixel(x, 187) != [255; 3]));
    app
}

/// What's copied of rows, without those that are headers.
fn lines(rows: Range<i32>) -> String {
    let rows = rows.filter(|row| row % 100 != 0);
    rows.map(|row| format!("line {row}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The last row in what's copied.
fn last_line(text: &str) -> i32 {
    let last = text.lines().last().unwrap();
    last.strip_prefix("line ").unwrap().parse().unwrap()
}

/// Selects from the start of the fifth row, at a height, through many others.
fn select_far(app: &mut App, y: u32) -> i32 {
    app.move_mouse(61, y);
    app.press();
    app.move_mouse(240, 450);
    app.run_for(Duration::from_secs(2));
    app.move_mouse(240, 180);
    app.release();
    let copied = copied(app);
    let last = last_line(&copied);
    assert!(last > 200, "it only got to {last}");
    assert_eq!(copied, lines(5..last + 1));
    assert_eq!(app.wait_for_offer(Board::Selection), copied);
    last
}

fn selects_in_a_list(name: &str) {
    let mut app = start_list(name);
    let last = select_far(&mut app, 137);

    // A row is added before all of them, while the first ones aren't mounted.
    let is_colored = |color| move |picture: &Picture| picture.pixel(275, 100) == color;
    app.press_key(&[], Key::F2);
    app.wait_for(is_colored(GREEN));
    assert_eq!(copied(&mut app), lines(5..last + 1));
    app.click_holding(Key::Shift, 240, 180);
    let moved = copied(&mut app);
    assert!((last - 2..=last).contains(&last_line(&moved)));
    assert_eq!(moved, lines(5..last_line(&moved) + 1));

    // Back at the top, where it started.
    app.move_mouse(150, 100);
    app.turn_wheel(-1000);
    // Before that, headers aren't selected either, and neither are rows that aren't there yet.
    let has_first_row =
        |picture: &Picture| (0..60).any(|x| (0..25).any(|y| picture.pixel(x, y) != [255; 3]));
    app.wait_for(|picture| has_first_row(picture) && first_selected(picture) == Some(150));
    app.click_holding(Key::Shift, 240, 187);
    assert_eq!(copied(&mut app), lines(5..7));

    app.press_key(&[Key::Ctrl], Key::A);
    assert_eq!(copied(&mut app), lines(-1..10000));
    app.click(61, 162);
    app.press_key(&[Key::Ctrl, Key::Shift], Key::End);
    assert_eq!(copied(&mut app), lines(5..10000));

    // Without the row it starts in, nothing is selected.
    select_far(&mut app, 162);
    app.wait_for(|picture| first_selected(picture).is_some());
    app.press_key(&[], Key::F3);
    app.wait_for(is_colored([0, 0, 255]));
    app.wait_for(|picture| first_selected(picture).is_none());
}

/// Where the first color is at the start of the lines. Text is gray there.
fn first_selected(picture: &Picture) -> Option<u32> {
    (0..200).find(|y| {
        let [red, _, blue] = picture.pixel(61, *y);
        blue > red.saturating_add(10)
    })
}

#[test]
fn selects_in_a_flat_list() {
    selects_in_a_list("SelectionFlatList");
}

/// Its views are used for other rows, and headers stick.
#[test]
fn selects_in_a_legend_list() {
    selects_in_a_list("SelectionLegendList");
}
