//! Checks that apps can be used by what's in their windows, on any screen.

use test_compositor::{
    App,
    Role::{Button, Field, PasswordField, Text},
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

#[test]
#[should_panic(expected = "there are 2 of text containing \"e\"")]
fn says_when_several_match() {
    let mut app = open("ToldWindows", 200, 200);
    app.click_on("Open");
    app.click_on("Send");
    app.wait_for_element(Text.containing("Done"));
    app.click_on(Text.containing("e"));
}
