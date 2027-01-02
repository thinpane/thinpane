//! Checks how `@thinpane/terminal` is used. Its own tests check what programs are told.

use std::time::Duration;

use thinpane_testing::{
    App, Board, Key,
    Role::{Button, Field, Terminal},
    State::Focused,
};

use crate::{assert_picture, open, open_scaled};

/// How large a cell is.
const WIDTH: u32 = 13;
const HEIGHT: u32 = 18;

/// The middle of a cell, by its column and row from 0.
fn cell(column: u32, row: u32) -> (u32, u32) {
    (column * WIDTH + WIDTH / 2, row * HEIGHT + HEIGHT / 2)
}

fn start(name: &str) -> App {
    let mut app = open(name, 400, 400);
    app.set_timeout(Duration::from_secs(8));
    app.wait_for_element(Terminal.named("Shell").with(Focused));
    app
}

/// Waits until this is what programs got since that was forgotten.
#[track_caller]
fn wait_for_data(app: &mut App, expected: &str) {
    // Debug writes control characters in another way than JSON.
    let expected = serde_json::to_string(expected).unwrap();
    app.wait_for_element(format!("got {expected}").as_str());
}

#[track_caller]
fn wait_for_text(app: &mut App, condition: impl Fn(&str) -> bool) {
    app.wait_for_elements(|elements| {
        let terminal = elements.find(Terminal.named("Shell"));
        let content = terminal.and_then(|terminal| terminal.content.as_deref());
        content.is_some_and(&condition)
    });
}

fn select(app: &mut App, from: (u32, u32), to: (u32, u32)) {
    app.move_mouse(from.0, from.1);
    app.press();
    app.move_mouse(to.0, to.1);
    app.release();
}

fn copy(app: &mut App) -> String {
    app.press_key(&[Key::Ctrl, Key::Shift], Key::C);
    app.wait_for_offer(Board::Clipboard)
}

#[test]
fn gives_programs_all_keys() {
    let mut app = start("Terminal");
    app.press_key(&[], Key::L);
    app.press_key(&[Key::Shift], Key::S);
    app.press_key(&[], Key::Enter);
    wait_for_text(&mut app, |text| text.starts_with("$ lS\n$"));
    // None of these moves the focus, scrolls, copies or selects.
    for (held, key) in [
        (&[][..], Key::Tab),
        (&[Key::Shift], Key::Tab),
        (&[], Key::Escape),
        (&[], Key::Up),
        (&[], Key::PageUp),
        (&[Key::Ctrl], Key::C),
        (&[Key::Ctrl], Key::A),
        (&[Key::Alt], Key::F),
        (&[Key::Ctrl], Key::B),
    ] {
        app.press_key(held, key);
    }
    wait_for_data(
        &mut app,
        "lS\r\t\u{1b}[Z\u{1b}\u{1b}[A\u{1b}[5~\u{3}\u{1}\u{1b}f\u{2}",
    );
    // The app can keep some.
    app.wait_for_element("kept 0");
    app.press_key(&[Key::Ctrl], Key::Equal);
    app.wait_for_element("kept 1");
    app.wait_for_element(Terminal.named("Shell").with(Focused));
}

#[test]
fn repeats_held_keys() {
    let mut app = start("Terminal");
    app.hold_key(&[], Key::A);
    wait_for_text(&mut app, |text| text.starts_with("$ aaa"));
}

#[test]
fn types_with_input_methods_in_terminals() {
    let mut app = start("Terminal");
    let first = app.wait_for_typing(|typing| typing.is_enabled && typing.cursor[0] > WIDTH as i32);
    assert!(!first.is_password);
    let before = app.wait_for(|picture| !picture.is_blank());
    app.compose("ni", (2, 2));
    // It's shown, but the program doesn't have it yet.
    app.wait_for(|picture| *picture != before);
    wait_for_data(&mut app, "");
    app.commit("你👋");
    wait_for_data(&mut app, "你👋");
    // The popup follows the cursor.
    app.wait_for_typing(|typing| typing.cursor[0] >= first.cursor[0] + 4 * WIDTH as i32);
    app.compose("h", (1, 1));
    app.compose("", (0, 0));
    app.press_key(&[], Key::A);
    wait_for_data(&mut app, "你👋a");
}

#[test]
fn types_accents_in_terminals() {
    let mut app = start("Terminal");
    app.use_keyboard("us", "intl");
    app.press_key(&[], Key::Quote);
    app.press_key(&[], Key::E);
    wait_for_data(&mut app, "é");
}

#[test]
fn pastes_in_terminals() {
    let mut app = start("Terminal");
    app.offer(Board::Clipboard, "one\ntwo\u{1b}[201~");
    app.press_key(&[Key::Ctrl, Key::Shift], Key::V);
    // Escape could be a key.
    wait_for_data(&mut app, "one\rtwo [201~");
    app.click_on("Forget");
    app.offer(Board::Selection, "three");
    let (x, y) = cell(5, 0);
    app.middle_click(x, y);
    wait_for_data(&mut app, "three");
}

#[test]
fn scrolls_through_the_history() {
    let mut app = start("TerminalHistory");
    wait_for_text(&mut app, |text| text.ends_with("line 100"));
    let (x, y) = cell(20, 3);
    app.move_mouse(x, y);
    app.turn_wheel(-3);
    wait_for_text(&mut app, |text| !text.contains("line 100"));
    // It scrolls smoothly.
    app.run_for(Duration::from_millis(500));
    let content = content(&mut app);
    // New output doesn't move it, and the wheel isn't a key here.
    app.click_on("More");
    app.click_on("More");
    app.run_for(Duration::from_millis(200));
    assert_eq!(self::content(&mut app), content);
    wait_for_data(&mut app, "");

    // Back at the end, it follows again.
    app.move_mouse(x, y);
    app.swipe(0.0, 500.0);
    wait_for_text(&mut app, |text| text.ends_with("line 102"));
    app.click_on("More");
    wait_for_text(&mut app, |text| text.ends_with("line 103"));

    // All the way up, with the scrollbar.
    app.move_mouse(396, 190);
    app.press();
    app.move_mouse(396, 0);
    app.release();
    wait_for_text(&mut app, |text| text.starts_with("line 1\nline 2\n"));
    // Typing shows the end.
    app.click(x, y);
    app.press_key(&[], Key::A);
    wait_for_text(&mut app, |text| text.ends_with("line 103"));

    // By pages, with shortcuts of the app. There are 11 rows.
    app.press_key(&[Key::Shift], Key::PageUp);
    wait_for_text(&mut app, |text| text.ends_with("line 92"));
    app.press_key(&[Key::Shift], Key::PageUp);
    wait_for_text(&mut app, |text| text.ends_with("line 81"));
    app.press_key(&[Key::Shift], Key::PageDown);
    app.press_key(&[Key::Shift], Key::PageDown);
    app.press_key(&[Key::Shift], Key::PageDown);
    wait_for_text(&mut app, |text| text.ends_with("line 103"));
}

fn content(app: &mut App) -> String {
    let terminal = app.wait_for_element(Terminal.named("Shell"));
    terminal.content.unwrap_or_default()
}

#[test]
fn selects_and_copies_in_terminals() {
    let mut app = start("TerminalHistory");
    wait_for_text(&mut app, |text| text.starts_with("line 90\n"));
    // From the second "i" to the next line.
    select(
        &mut app,
        (WIDTH + 1, HEIGHT / 2),
        (4 * WIDTH + 1, HEIGHT + 5),
    );
    assert_eq!(app.wait_for_offer(Board::Selection), "ine 90\nline");
    assert_eq!(copy(&mut app), "ine 90\nline");

    let (x, y) = cell(1, 2);
    app.run_for(Duration::from_millis(600));
    app.click(x, y);
    app.click(x, y);
    assert_eq!(copy(&mut app), "line");
    app.click(x, y);
    assert_eq!(copy(&mut app).trim_end(), "line 92");

    // Past the edge, it scrolls.
    let (x, y) = cell(0, 5);
    app.run_for(Duration::from_millis(600));
    app.move_mouse(x + WIDTH, y);
    app.press();
    app.move_mouse_around(0, -50);
    wait_for_text(&mut app, |text| text.starts_with("line 80\n"));
    app.release();
    let copied = copy(&mut app);
    assert!(
        copied.contains("line 82\n") && copied.ends_with("line 94\nl"),
        "{copied}"
    );
    wait_for_data(&mut app, "");
}

#[test]
fn shows_full_screen_programs() {
    let mut app = start("TerminalProgram");
    wait_for_text(&mut app, |text| text.starts_with("before"));
    app.press_key(&[], Key::S);
    wait_for_text(&mut app, |text| {
        text.starts_with("┌ editor ┐\n\n    middle")
    });
    // It gets the mouse, unless Shift is held.
    app.click_on("Forget");
    let (x, y) = cell(5, 2);
    app.click(x, y);
    app.turn_wheel(1);
    wait_for_data(
        &mut app,
        "\u{1b}[<0;6;3M\u{1b}[<0;6;3m\u{1b}[<65;6;3M\u{1b}[<65;6;3M",
    );
    // That was a click too.
    app.run_for(Duration::from_millis(600));
    app.click_holding(Key::Shift, x, y);
    app.click_holding(Key::Shift, x, y);
    assert_eq!(copy(&mut app), "middle");

    app.click_on("Forget");
    app.click(x, y);
    app.offer(Board::Clipboard, "a\nb");
    app.click_on("Forget");
    app.wait_for_element("got \"\"");
    app.click_holding(Key::Shift, x, y);
    app.press_key(&[Key::Ctrl, Key::Shift], Key::V);
    wait_for_data(&mut app, "\u{1b}[200~a\nb\u{1b}[201~");

    // It's told what it asks, and its size.
    app.click_on("Shrink");
    app.wait_for_element("30 by 5");
    app.click_on("Forget");
    app.wait_for_element("got \"\"");
    app.click_holding(Key::Shift, x, y);
    app.press_key(&[Key::Shift], Key::Slash);
    wait_for_data(&mut app, "?\u{1b}[3;11R\u{1b}[8;5;30t\u{1b}[?62;22c");

    app.press_key(&[], Key::Q);
    wait_for_text(&mut app, |text| text.starts_with("before"));
}

#[test]
fn limits_the_size_of_terminals() {
    let mut app = start("TerminalLimit");
    app.press_key(&[], Key::S);
    wait_for_text(&mut app, |text| text.contains("middle"));
    app.wait_for_element("fits 30 by 11");
    app.click_on(Button.named("Limit"));
    app.wait_for_element("has 20 by 5");

    // The last cell, and then next to it, where the program has nothing.
    app.click_on("Forget");
    wait_for_data(&mut app, "");
    let click = |app: &mut App, column, row| {
        let (x, y) = cell(column, row);
        app.click(x, y);
    };
    click(&mut app, 20, 2);
    click(&mut app, 5, 5);
    click(&mut app, 19, 4);
    wait_for_data(&mut app, "\u{1b}[<0;20;5M\u{1b}[<0;20;5m");
    // It's held, so the program hears of it at the edge.
    app.click_on("Forget");
    wait_for_data(&mut app, "");
    select(&mut app, cell(18, 1), cell(25, 8));
    wait_for_data(&mut app, "\u{1b}[<0;19;2M\u{1b}[<32;20;5M\u{1b}[<0;20;5m");
    // It has the keyboard too if that's clicked.
    app.click_on("Forget");
    click(&mut app, 25, 8);
    app.press_key(&[Key::Shift], Key::Slash);
    app.wait_for_element("answers \"\\u001b[3;11R\\u001b[8;5;20t\\u001b[?62;22c\"");

    // What fits is still told, and not because of the limit.
    app.click_on("Lower");
    app.wait_for_element("fits 30 by 11, 30 by 8");

    // It grows back to what fits by now.
    click(&mut app, 25, 7);
    app.press_key(&[], Key::Q);
    wait_for_text(&mut app, |text| !text.contains("middle"));
    app.click_on(Button.named("No limit"));
    app.wait_for_element("has 30 by 8");
    click(&mut app, 25, 7);
    app.press_key(&[], Key::S);
    wait_for_text(&mut app, |text| text.contains("middle"));
    app.click_on("Forget");
    wait_for_data(&mut app, "");
    click(&mut app, 29, 7);
    wait_for_data(&mut app, "\u{1b}[<0;30;8M\u{1b}[<0;30;8m");
    app.wait_for_element("fits 30 by 11, 30 by 8");
}

#[test]
fn selects_in_limited_terminals() {
    let mut app = start("TerminalLimit");
    app.press_key(&[], Key::S);
    wait_for_text(&mut app, |text| text.contains("middle"));
    app.click_on(Button.named("Limit"));
    app.wait_for_element("has 20 by 5");
    // To what's next to the last column, and below the last row.
    for to in [cell(25, 2), cell(4, 9)] {
        app.run_for(Duration::from_millis(600));
        app.move_mouse(4 * WIDTH + 1, 2 * HEIGHT + 5);
        app.press_key_for(&[], Key::Shift, |app| {
            app.press();
            app.move_mouse(to.0, to.1);
            app.release();
        });
        assert_eq!(copy(&mut app).trim_end(), "middle");
    }
}

#[test]
fn opens_links_in_terminals() {
    let mut app = start("TerminalLinks");
    wait_for_text(&mut app, |text| text.contains("example"));
    let (x, y) = cell(2, 0);
    // A click alone is for selecting.
    app.click(x, y);
    app.click_holding(Key::Ctrl, x, y);
    app.wait_for_element("opened https://example.org/a");
    let (x, y) = cell(8, 1);
    app.click_holding(Key::Ctrl, x, y);
    // The dot is the end of the sentence.
    app.wait_for_element("opened https://example.org/b");
    app.press_key_for(&[], Key::Ctrl, |app| {
        app.move_mouse(x + 1, y);
        app.wait_for_cursor(Some("pointer"));
    });
}

#[test]
fn programs_copy_only_if_the_app_lets_them() {
    let mut app = start("TerminalCopies");
    app.offer(Board::Clipboard, "a secret");
    wait_for_data(&mut app, "");
    app.press_key(&[Key::Ctrl, Key::Shift], Key::V);
    wait_for_data(&mut app, "a secret");
    app.click_on(Button.named("Allow"));
    assert_eq!(app.wait_for_offer(Board::Clipboard), "from a program");
    // It asked for it too.
    wait_for_data(&mut app, "");
}

#[test]
fn drives_terminals() {
    let mut app = start("Terminal");
    app.click_on(Field.named("Other"));
    app.type_into(Terminal.named("Shell"), "ls");
    wait_for_text(&mut app, |text| text.starts_with("$ ls"));
    app.type_text(" -l");
    wait_for_data(&mut app, "ls -l");
}

#[test]
fn draws_terminals() {
    for (scale, suffix) in [(1.0, ""), (1.25, "@1.25x"), (2.0, "@2x")] {
        let mut app = open_scaled("TerminalLook", 560, 400, scale);
        // Its cursor is on.
        let picture = app.wait_for(|picture| {
            let y = (327.0 * scale) as u32;
            (0..picture.width()).any(|x| picture.pixel(x, y) == [0xff, 0x88, 0])
        });
        assert_picture(&format!("TerminalLook{suffix}"), &picture);
    }
}

#[test]
fn draws_pictures_in_terminals() {
    const COLORS: [[u8; 3]; 3] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    for scale in [1.0, 1.25] {
        let mut app = open_scaled("TerminalPicture", 400, 400, scale);
        // Cells are whole pixels, so their size is only about that.
        let (width, height) = if scale == 1.0 { (13, 18) } else { (16, 23) };
        app.wait_for(|picture| {
            (0..10).all(|row| {
                (0..30).all(|column| {
                    (0..2).all(|half| {
                        let x = column * width + width / 2;
                        let y = row * height + height / 4 + half * height / 2;
                        let color = COLORS[(column + 2 * row + half) as usize % 3];
                        picture.pixel(x, y) == color
                    })
                })
            })
        });
    }
}
