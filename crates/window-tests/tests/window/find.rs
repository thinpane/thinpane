//! Checks that apps can be used by what's in their windows, on any screen.

use std::time::Duration;

use test_compositor::{
    App, DriveOptions, Picture,
    Role::{Button, Field, PasswordField, Text},
    State::{Disabled, Focused},
};

use crate::{command, open, open_scaled, output};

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

fn drive(app: &str, script: &str) -> (Result<(), String>, String) {
    let options = DriveOptions {
        size: Some((200, 500)),
        timeout: Duration::from_secs(5),
    };
    let mut printed = Vec::new();
    let result = test_compositor::drive(command(app), &options, script, &mut printed);
    (result, String::from_utf8(printed).unwrap())
}

#[test]
fn does_what_scripts_say() {
    let picture = output("driven.png");
    let script = format!(
        r#"
# Comments and empty lines are skipped.
type field "Message" "ab"
key left
type "c"
wait field "Message" focused with "acb"
wait "Typed acb"
gone "Typed ab"
screenshot {}
elements
"#,
        picture.display()
    );
    let (result, printed) = drive("AssistedText", &script);
    assert_eq!(result, Ok(()));
    let line = "\n  field \"Message\" focused multiline with \"acb\"\n";
    assert!(printed.contains(line), "{printed}");
    assert_eq!(Picture::open(&picture).height(), 500);

    // The first line that fails is the last.
    let script = "click \"Press\"\nclick \"Disabled\"\nelements";
    let (result, printed) = drive("Assisted", script);
    let error = result.unwrap_err();
    let expected =
        "line 2: click \"Disabled\"\nelement \"Disabled\" is disabled. The windows have:";
    assert!(error.starts_with(expected), "{error}");
    assert!(error.contains("text \"Pressed\""), "{error}");
    assert_eq!(printed, "");
}

#[test]
fn scripts_can_scroll() {
    let script = r#"
wait "Title"
scroll group "" 5
click button "Next"
wait button "Next" focused
"#;
    assert_eq!(drive("Assisted", script).0, Ok(()));
}
