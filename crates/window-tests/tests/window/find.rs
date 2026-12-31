//! Checks that apps can be used by what's in their windows, on any screen.

use thinpane_testing::{
    App, Key,
    Role::{self, Button, Field, PasswordField, Text},
    State::{Disabled, Focused},
};

use crate::{command, open, open_scaled};

#[test]
fn clicks_and_types_by_name() {
    for scale in [1.0, 1.5, 2.0] {
        let mut app = open_scaled("Assisted", 200, 500, scale);
        app.click_on("Press");
        app.wait_for_element("Pressed");
        assert!(app.wait_for_element("Disabled").is(Disabled));
        app.type_into("Field", "One");
        app.click_on("Press");
        app.type_into("Field", ", two");
        app.wait_for_element(Field.named("Field").with_content("One, two"));
        // They have to be scrolled into view.
        app.click_on("Title");
        app.click_on("Next");
        app.wait_for_element(Button.named("Next").with(Focused));
        assert!(app.close().success());
    }
}

#[test]
fn types_into_one_field_after_another() {
    let mut app = open("AssistedText", 200, 500);
    for part in ["a", "b", "c"] {
        app.type_into("Secret", part);
        app.type_into("Message", part);
    }
    app.wait_for_element("Typed abc");
    app.wait_until_gone("Typed ab");
    let content = "•".repeat(10);
    app.wait_for_element(PasswordField.named("Secret").with_content(content));
}

#[test]
fn clicks_in_any_window() {
    // With a title bar of the desktop's, and with ours.
    let desktops = [
        App::launch(command("ToldWindows"), 200, 200, 2.0),
        App::launch_without_title_bars(command("ToldWindows"), Some((200, 200)), 1.0),
        App::launch_without_title_bars(command("ToldWindows"), Some((200, 200)), 2.0),
    ];
    for mut app in desktops {
        app.click_on("Open");
        app.click_on("Send");
        app.wait_for_element(Text.named("Sent"));
        assert_eq!(app.elements().find("Send").unwrap().window, 1);
    }
}

/// What's in the window, in the order it's read.
fn names(app: &mut App) -> Vec<String> {
    app.wait_until_still();
    let elements = app.elements();
    let named = elements.iter().skip(1).filter(|one| !one.name.is_empty());
    named.map(|one| one.name.clone()).collect()
}

#[test]
fn reads_rows_that_lists_place_from_the_top() {
    let mut app = open("Placed", 200, 200);
    let rows = ["One", "Open One", "Two", "Open Two", "Three", "Open Three"];
    let all = [&["Title"][..], &rows, &["End"]].concat();
    assert_eq!(names(&mut app), all);
    for name in ["Open One", "Open Two", "Open Three"] {
        app.press_key(&[], Key::Tab);
        app.wait_for_element(Button.named(name).with(Focused));
    }
}

#[test]
fn reads_lists_in_order_as_they_change() {
    let mut app = open("Conversation", 200, 300);
    let check = |app: &mut App| {
        let names = names(app);
        let rows = names.iter().filter(|name| name.contains(' '));
        let rows: Vec<_> = rows.cloned().collect();
        let first = rows.iter().find_map(|name| name.strip_prefix("Message "));
        let first: usize = first.unwrap().parse().unwrap();
        // The first may only have its answer in view.
        let start = rows.iter().position(|name| name.starts_with("Message"));
        let expected =
            (first..).flat_map(|row| [format!("Message {row}"), format!("Answer {row}")]);
        let rows = &rows[start.unwrap()..];
        assert!(rows.len() > 8, "{rows:?}");
        assert_eq!(rows, expected.take(rows.len()).collect::<Vec<_>>());
        first
    };
    app.wait_for_element("Message 40");
    let end = check(&mut app);
    for count in 41..=45 {
        app.click_on("Add");
        app.wait_for_element(&*format!("Message {count}"));
        check(&mut app);
    }
    app.scroll_on(Role::List, -8);
    assert!(check(&mut app) < end);
    app.scroll_on(Role::List, 20);
    app.wait_for_element("Message 45");
    assert!(check(&mut app) > end);
}

#[test]
fn reads_what_is_raised_in_its_place() {
    let mut app = open("Raised", 200, 300);
    let list = ["Title", "One", "Two", "Three"];
    let all = [&["Menu", "Covered", "Nothing"][..], &list].concat();
    assert_eq!(names(&mut app), all);
    for name in &all[..3] {
        app.press_key(&[], Key::Tab);
        app.wait_for_element(Button.named(*name).with(Focused));
    }

    // It's in front of what it covers then, and read after that.
    app.click_on("Menu");
    app.click_on("Pick");
    app.wait_for_element("Picked");
    assert_eq!(names(&mut app)[..4], ["Covered", "Menu", "Pick", "Picked"]);

    // The header covers the second row and half of the third.
    app.move_mouse(100, 120);
    app.swipe(0.0, 45.0);
    app.wait_for_element("Five");
    let names = names(&mut app);
    let title = names.iter().position(|name| name == "Title").unwrap();
    assert_eq!(
        names[title - 1..=title + 1],
        ["Two", "Title", "Three"],
        "{names:?}"
    );
}

#[test]
#[should_panic(expected = "there are 2 of text containing \"e\"")]
fn says_when_several_match() {
    let mut app = open("ToldWindows", 200, 200);
    app.click_on("Open");
    app.click_on("Send");
    app.wait_for_element(Text.containing("Done"));
    app.click_on(Text.containing("e"));
}
