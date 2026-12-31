//! Checks what screen readers are told, by standing in for one.

use test_compositor::{
    Act, App, By, Key,
    Role::{
        Button, Field, Group, Heading, MenuItem, PasswordField, Progress, Slider, Switch, Text,
    },
    ScreenReader,
    State::{Busy, Checked, Focused, Mixed},
};

use crate::{command, open};

/// Opens an app that a screen reader runs for from the start.
fn open_read(name: &str) -> (App, ScreenReader) {
    let mut app = open(name, 200, 500);
    let reader = app.start_screen_reader();
    (app, reader)
}

/// Waits until this is all that's in the windows.
#[track_caller]
fn wait_for_all(app: &mut App, expected: &str) {
    app.wait_for_elements(|elements| elements.to_string() == expected);
}

/// Waits until a field has this text in it.
#[track_caller]
fn wait_for_content(app: &mut App, name: &str, expected: &str) {
    app.wait_for_elements(|elements| {
        let field = elements.find(name);
        field.and_then(|field| field.content.as_deref()) == Some(expected)
    });
}

#[track_caller]
fn wait_for_volume(app: &mut App, expected: f64) {
    app.wait_for_elements(|elements| {
        let slider = elements.find(Slider.named("Volume"));
        slider.is_some_and(|slider| slider.value == Some(expected))
    });
}

#[test]
fn tells_screen_readers_what_is_shown() {
    let (mut app, reader) = open_read("Accessible");
    let shown = r#"window "Accessible" focused
  heading "Chats"
  text "Two new messages"
  button "Send, Paper plane" (To everyone)
  button "Close" disabled
  text "Not sent"
  text "Draft"
  group "Alice, Hello" selectable
    button "Call"
  list ""
    list item ""
      text "One"
  checkbox "Sound" checked
  switch "Dark" checked
  progress "Upload" busy 4
  text "Name"
  field "Name" with "Bob"
  field "" multiline read-only disabled
  password field "Password" with "••••••"
  text "Shown"
"#;
    wait_for_all(&mut app, shown);

    app.click_on("Send, Paper plane");
    reader.wait_for_announcement(&mut app, "Sent");
    wait_for_all(
        &mut app,
        &shown
            .replace("Not sent", "Sent")
            .replace("  text \"Draft\"\n", "")
            .replace("selectable", "selectable selected")
            .replace("\"Sound\" checked", "\"Sound\" mixed")
            .replace("everyone)", "everyone) focused")
            .replace("\"Accessible\" focused", "\"Accessible\""),
    );
}

#[test]
fn tells_screen_readers_where_things_are() {
    let mut app = open("AccessibleDialog", 200, 500);
    // The first and last are the neighbors of those in view, to scroll to them.
    wait_for_all(
        &mut app,
        r#"window "AccessibleDialog" focused
  dialog "Pick one" modal
    group ""
      text "2"
      text "3"
      text "4"
      text "5"
      text "6"
"#,
    );
    let area = |app: &mut App, name: &str| {
        let area = app.wait_for_element(name).area;
        [area.x, area.y, area.width, area.height]
    };
    assert_eq!(area(&mut app, "Pick one"), [10.0, 20.0, 80.0, 40.0]);
    assert_eq!(area(&mut app, "4"), [10.0, 30.0, 80.0, 20.0]);
    app.move_mouse(50, 40);
    app.turn_wheel(1);
    app.wait_for_elements(|elements| elements.find("4").is_some_and(|text| text.area.y == 0.0));
    // What comes into view can be read as well.
    app.turn_wheel(-2);
    app.wait_for_element(Text.named("1"));
}

#[test]
fn tells_screen_readers_only_of_the_modal() {
    let mut app = open("ToldModal", 200, 500);
    wait_for_all(
        &mut app,
        r#"window "ToldModal" focused
  dialog "" modal
    text "In front"
"#,
    );
}

#[test]
fn screen_readers_can_use_all_windows() {
    let (mut app, reader) = open_read("ToldWindows");
    let main = "window \"ToldWindows\" focused\n  button \"Open\"\n";
    wait_for_all(&mut app, main);
    reader.act("Open", Act::Press).unwrap();
    let both = r#"window "ToldWindows"
  button "Open"
window "Other" focused
  button "Send"
  text "Not sent"
"#;
    wait_for_all(&mut app, both);
    reader.act("Send", Act::Press).unwrap();
    // It's said in the window with the keyboard.
    reader.wait_for_announcement(&mut app, "Done");
    let sent = "text \"Sent\"\n  text \"Done\"";
    wait_for_all(&mut app, &both.replace("text \"Not sent\"", sent));
}

#[test]
fn buttons_do_what_the_user_wants() {
    let mut app = open("UsedButtons", 200, 500);
    let shown = r#"window "UsedButtons" focused
  button "Save"
  button "Print" disabled
  button "Send" disabled
  button "Close"
  text ""
"#;
    wait_for_all(&mut app, shown);
    // The keyboard skips those that are disabled.
    app.press_key(&[], Key::Tab);
    app.press_key(&[], Key::Enter);
    app.wait_for_element(Text.named("save"));
    app.press_key(&[], Key::Tab);
    app.wait_for_element(Button.named("Close").with(Focused));
    app.press_key(&[], Key::Space);
    app.wait_for_element(Text.named("save close"));
    for y in [50, 85, 10] {
        app.click(100, y);
    }
    app.wait_for_element(Text.named("save close save"));
}

#[test]
fn switches_do_what_the_user_wants() {
    const NOTHING: &[Key] = &[];
    let (mut app, reader) = open_read("UsedSwitches");
    let shown = r#"window "UsedSwitches" focused
  switch "Sound"
  switch "Stuck" checked
  switch "Disabled" disabled
  text ""
"#;
    wait_for_all(&mut app, shown);
    app.click(22, 12);
    app.wait_for_element(Text.named("true"));
    app.wait_for_element(Switch.named("Sound").with(Checked).with(Focused));
    app.press_key(NOTHING, Key::Space);
    app.wait_for_element(Text.named("true false"));
    reader.act("Sound", Act::Press).unwrap();
    app.wait_for_element(Text.named("true false true"));
    // Neither the one that's disabled nor the one that stays says anything else.
    app.click(22, 60);
    app.click(22, 36);
    app.wait_for_element(Text.named("true false true false"));
    app.wait_for_element(Switch.named("Stuck").with(Checked).with(Focused));
}

#[test]
fn indicators_say_whether_something_happens() {
    let mut app = open("Indicator", 200, 500);
    app.wait_for_element(Progress.named("Loading").with(Busy).with(Mixed));
    app.click(30, 30);
    app.wait_for_element(Progress.named("Loading").with(Mixed).without(Busy));
    app.click(30, 30);
    wait_for_all(&mut app, "window \"Indicator\"\n  group \"\" focused\n");
}

#[test]
fn lists_say_that_they_refresh() {
    let mut app = open("Refreshing", 200, 500);
    app.wait_for_elements(|elements| elements.has(Group));
    app.click(40, 80);
    app.wait_for_elements(|elements| {
        elements.has(Progress.named("Refreshing").with(Busy).with(Mixed))
    });
}

#[test]
fn screen_readers_can_use_menus() {
    let (mut app, reader) = open_read("MenuFields");
    app.wait_for_element(Field.named("First").with(Focused));
    app.press_key(&[], Key::Menu);
    // Nothing is selected yet.
    let fields = "  field \"First\" with \"one two\"\n  field \"Without\"\n  text \"\"\n";
    let shown = r#"  menu ""
    menu item "Cut" disabled
    menu item "Copy" disabled
    menu item "Paste" focused
    menu item "Select All"
"#;
    let window = "window \"MenuFields\"\n";
    wait_for_all(&mut app, &format!("{window}{fields}{shown}"));
    app.press_key(&[], Key::Down);
    app.wait_for_element(MenuItem.named("Select All").with(Focused));
    reader.act("Select All", Act::Press).unwrap();
    // The field never lost the focus, as far as the app knows.
    let with_focus = fields.replace("\"First\"", "\"First\" focused");
    wait_for_all(&mut app, &format!("{window}{with_focus}"));
    assert_eq!(reader.cursor("First").unwrap(), 7);

    // The app wants no menu in the other, so the keyboard still types.
    app.right_click(10, 60);
    app.press_key(&[], Key::A);
    wait_for_content(&mut app, "First", "a");
}

#[test]
fn menus_and_alerts_have_the_users_language() {
    let open_in_italian = |name| {
        let mut command = command(name);
        command.env("LANGUAGE", "it_IT");
        App::launch(command, 200, 500, 1.0)
    };
    let mut app = open_in_italian("MenuFields");
    app.wait_for_element(Field.named("First").with(Focused));
    app.press_key(&[], Key::Menu);
    app.wait_for_element(MenuItem.named("Incolla").with(Focused));

    let mut app = open_in_italian("Alerts");
    let reader = app.start_screen_reader();
    app.wait_for_element(Text.named("Nothing"));
    reader.act("Alert 4", Act::Press).unwrap();
    let shown = r#"window "Alerts"
  dialog "" modal
    alert dialog "Sign in"
      text "Sign in"
      field "Nome utente" focused
      password field "Password"
      button "Annulla"
      button "OK"
"#;
    wait_for_all(&mut app, shown);
}

#[test]
fn alerts_do_what_the_user_picks() {
    const NOTHING: &[Key] = &[];
    let (mut app, reader) = open_read("Alerts");
    app.wait_for_element(Text.named("Nothing"));
    let open = |app: &mut App, alert: i32, shown: &str| {
        reader.act(&format!("Alert {alert}"), Act::Press).unwrap();
        wait_for_all(
            app,
            &format!("window \"Alerts\"\n  dialog \"\" modal\n{shown}"),
        );
    };
    let is_last = |app: &mut App, last: &str| {
        app.wait_for_element(Text.named(last));
    };

    let shown = r#"    alert dialog "Delete this chat?"
      text "Delete this chat?"
      group ""
        text "Its 24 messages can't be brought back."
      button "Cancel" focused
      button "Delete"
"#;
    // Enter doesn't delete anything on its own.
    open(&mut app, 1, shown);
    app.press_key(NOTHING, Key::Enter);
    is_last(&mut app, "Cancel");
    open(&mut app, 1, shown);
    app.press_key(NOTHING, Key::Tab);
    app.wait_for_element(Button.named("Delete").with(Focused));
    app.press_key(NOTHING, Key::Enter);
    is_last(&mut app, "Delete");
    open(&mut app, 1, shown);
    app.press_key(NOTHING, Key::Escape);
    is_last(&mut app, "Cancel");

    let shown = r#"    alert dialog "Save the changes?"
      text "Save the changes?"
      button "Save" focused
      button "Keep both"
      button "Discard"
"#;
    open(&mut app, 2, shown);
    // Next to it.
    app.click(5, 490);
    is_last(&mut app, "Dismissed");
    open(&mut app, 2, shown);
    reader.act("Keep both", Act::Press).unwrap();
    is_last(&mut app, "Keep both");

    let shown = r#"    alert dialog "New folder"
      text "New folder"
      group ""
        text "What should it be called?"
      field "New folder" focused with "Work"
      button "Cancel"
      button "OK"
"#;
    open(&mut app, 3, shown);
    app.press_key(NOTHING, Key::A);
    app.press_key(NOTHING, Key::Enter);
    is_last(&mut app, "Worka");

    let shown = r#"    alert dialog "Sign in"
      text "Sign in"
      field "Login" focused
      password field "Password"
      button "Cancel"
      button "OK"
"#;
    open(&mut app, 4, shown);
    app.press_key(NOTHING, Key::A);
    app.press_key(NOTHING, Key::Enter);
    app.wait_for_element(PasswordField.named("Password").with(Focused));
    app.press_key(NOTHING, Key::B);
    app.press_key(NOTHING, Key::Enter);
    is_last(&mut app, "a, b");

    // The second waits for the first.
    open(
        &mut app,
        5,
        "    alert dialog \"First\"\n      text \"First\"\n      button \"One\" focused\n",
    );
    app.press_key(NOTHING, Key::Escape);
    app.wait_for_element(Button.named("Two").with(Focused));
    app.press_key(NOTHING, Key::Escape);
    is_last(&mut app, "Two");
}

#[test]
fn screen_readers_can_start_later() {
    let mut app = open("AccessibleDialog", 200, 500);
    app.wait_for(|picture| !picture.is_blank());
    for _ in 0..2 {
        // The second one has to be told everything again.
        app.wait_for_element("3");
        app.stop_screen_reader();
    }
}

#[test]
fn screen_readers_can_press() {
    let (mut app, reader) = open_read("Assisted");
    app.wait_for_element(Text.named("Nothing"));
    // The bold part belongs to the link, and links next to each other stay apart.
    let text = reader.read().unwrap().to_string();
    let links = r#"  link "Read the full termsHelp"
    link "the full terms"
    button "Help"
"#;
    assert!(text.contains(links), "{text}");
    for (name, expected) in [
        ("Press", "Pressed"),
        ("Tap", "Tapped"),
        ("Activate", "activate"),
        ("the full terms", "Terms"),
        ("Help", "Help"),
        ("Read the full termsHelp", "Text"),
    ] {
        reader.act(name, Act::Press).unwrap();
        app.wait_for_element(Text.named(expected));
    }
    assert!(reader.act("Disabled", Act::Press).is_err());

    // Each in its own place in the line.
    let terms = app.wait_for_element("the full terms").area;
    let help = app.wait_for_element(Button.named("Help")).area;
    assert!(
        terms.x > 20.0 && (terms.x + terms.width - help.x).abs() <= 1.0,
        "{terms:?} {help:?}"
    );
}

#[test]
fn screen_readers_can_change_values() {
    let (mut app, reader) = open_read("Assisted");
    wait_for_volume(&mut app, 5.0);
    reader.act("Volume", Act::Set(9.0)).unwrap();
    wait_for_volume(&mut app, 6.0);
    reader.act("Volume", Act::Set(0.0)).unwrap();
    wait_for_volume(&mut app, 5.0);
}

#[test]
fn screen_readers_can_move_the_focus() {
    let (mut app, reader) = open_read("Assisted");
    app.wait_for_element(Text.named("Nothing"));
    reader.act("Field", Act::Focus).unwrap();
    app.wait_for_element(Field.named("Field").with(Focused));
    app.wait_for_element(Text.named("Focused"));

    // It's out of view.
    let top = app.wait_for_element("Field").area.y;
    let wait_for_title = |app: &mut App| {
        app.wait_for_elements(|elements| {
            let title = elements.find("Title");
            title.is_some_and(|title| title.area.y == top)
        });
    };
    reader.act("Title", Act::ScrollTo).unwrap();
    wait_for_title(&mut app);

    // The app can do the same, also with what the keyboard can't get to.
    reader.act("To field", Act::Press).unwrap();
    app.wait_for_element(Field.named("Field").with(Focused));
    reader.act("To title", Act::Press).unwrap();
    app.wait_for_element(Heading.named("Title").with(Focused));
    wait_for_title(&mut app);
    app.press_key(&[], Key::Tab);
    app.wait_for_element(Button.named("Next").with(Focused));
    app.wait_for_element(Text.named("After"));
}

#[test]
fn screen_readers_can_read_by_letter() {
    const TEXT: &str = "Hello big world\nBye";
    let (mut app, reader) = open_read("AssistedText");
    app.wait_for_element(TEXT);
    assert_eq!(reader.text(TEXT).unwrap(), TEXT);
    assert_eq!(reader.read_by(TEXT, By::Letter, 1).unwrap(), "e");
    assert_eq!(reader.read_by(TEXT, By::Word, 7).unwrap(), "big ");
    // It's too long for a single line.
    assert_eq!(reader.read_by(TEXT, By::Line, 0).unwrap(), "Hello big ");
    assert_eq!(reader.read_by(TEXT, By::Line, 12).unwrap(), "world\n");
    assert_eq!(reader.read_by(TEXT, By::Line, 17).unwrap(), "Bye");

    // Where they are in the window.
    let area = |index: i32| -> (i32, i32, i32, i32) {
        reader
            .ask(TEXT, "GetCharacterExtents", &(index, 1u32))
            .unwrap()
    };
    let (first, second, wrapped) = (area(0), area(1), area(10));
    assert_eq!((first.0, first.1), (0, 0));
    assert!(
        (first.0 + first.2 - second.0).abs() <= 1,
        "{first:?} {second:?}"
    );
    assert_eq!((wrapped.0, wrapped.1), (0, first.3));

    assert!(
        reader
            .ask::<_, bool>(TEXT, "SetSelection", &(0, 6, 9))
            .unwrap()
    );
    app.run_until(
        || {
            reader
                .ask(TEXT, "GetSelection", &(0,))
                .is_ok_and(|range: (i32, i32)| range == (6, 9))
        },
        || "it isn't selected".to_owned(),
    );
}

#[test]
fn screen_readers_can_edit() {
    let (mut app, reader) = open_read("AssistedText");
    app.wait_for_element(Field.named("Message"));
    assert_eq!(reader.text("Message").unwrap(), "");
    reader.act("Message", Act::Focus).unwrap();
    app.wait_for_element(Field.named("Message").with(Focused));

    // They hear of what's typed.
    app.press_key(&[], Key::A);
    reader.wait_for_announcement(&mut app, "insert a");
    app.press_key(&[], Key::B);
    reader.wait_for_announcement(&mut app, "insert b");
    app.wait_for_element(Text.named("Typed ab"));
    assert_eq!(reader.cursor("Message").unwrap(), 2);
    app.press_key(&[], Key::Left);
    reader.wait_for_announcement(&mut app, "cursor at 1");
    app.press_key(&[], Key::Backspace);
    reader.wait_for_announcement(&mut app, "delete a");

    // The app hears of what they do, as if it was typed.
    assert!(reader.set_text("Message", "One\nand two").unwrap());
    app.wait_for_element(Text.named("Typed One\nand two"));
    assert_eq!(reader.read_by("Message", By::Line, 5).unwrap(), "and two");
    assert!(
        reader
            .ask::<_, bool>("Message", "SetCaretOffset", &(4,))
            .unwrap()
    );
    app.wait_for_element(Text.named("Selected 4 to 4"));
    assert!(
        reader
            .ask::<_, bool>("Message", "SetSelection", &(0, 0, 3))
            .unwrap()
    );
    app.wait_for_element(Text.named("Selected 0 to 3"));
    app.press_key(&[], Key::X);
    wait_for_content(&mut app, "Message", "x\nand two");
    reader.set_text("Message", &"long ".repeat(10)).unwrap();
    let expected = "long ".repeat(4);
    wait_for_content(&mut app, "Message", &expected);
    reader.set_text("Message", "").unwrap();
    wait_for_content(&mut app, "Message", "");

    assert!(!reader.set_text("Fixed", "Changed").unwrap_or(false));
    assert_eq!(reader.text("Fixed").unwrap(), "Locked");
}

#[test]
fn screen_readers_never_hear_passwords() {
    let (mut app, reader) = open_read("AssistedText");
    app.wait_for_element(PasswordField.named("Secret"));
    assert_eq!(reader.text("Secret").unwrap(), "•".repeat(7));
    reader.act("Secret", Act::Focus).unwrap();
    app.wait_for_element(PasswordField.named("Secret").with(Focused));
    app.press_key(&[], Key::End);
    app.press_key(&[], Key::X);
    reader.wait_for_announcement(&mut app, "insert •");
    assert_eq!(reader.text("Secret").unwrap(), "•".repeat(8));
}

#[test]
fn apps_can_announce() {
    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    let mut app = open("Announcing", 200, 500);
    app.wait_for(|picture| picture.pixel(100, 400) == RED);
    let reader = app.start_screen_reader();
    // The app knows of it.
    app.wait_for(|picture| picture.pixel(100, 400) == GREEN);
    app.wait_for_element(Button.named("Save"));
    // The same can be said again.
    for _ in 0..2 {
        reader.act("Save", Act::Press).unwrap();
        reader.wait_for_announcement(&mut app, "Saved");
    }
    app.stop_screen_reader();
    app.wait_for(|picture| picture.pixel(100, 400) == RED);
}
