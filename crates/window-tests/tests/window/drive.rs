//! Checks what `thinpane drive` does with scripts.

use std::time::Duration;

use test_compositor::{DriveOptions, Picture};

use crate::{command, output};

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
fn scrolls() {
    let script = r#"
wait "Title"
scroll group "" 5
click button "Next"
wait button "Next" focused
"#;
    assert_eq!(drive("Assisted", script).0, Ok(()));
}

#[test]
fn stops_at_errors_that_the_app_does_not_catch() {
    // The app may catch others, or only wants to tell about them.
    let (result, printed) = drive("Failing", "click \"Complain\"\nelements");
    assert_eq!(result, Ok(()));
    assert!(printed.contains("button \"Break\""), "{printed}");
    for (button, message) in [("Throw", "Something is wrong"), ("Break", "missing")] {
        let script = format!("click \"{button}\"\ngone \"Nothing\"\nelements");
        // Also with the last line.
        for script in [script.as_str(), script.lines().next().unwrap()] {
            let error = drive("Failing", script).0.unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }
}

#[test]
fn finds_all_that_it_prints() {
    let (result, printed) = drive("Described", "elements");
    assert_eq!(result, Ok(()));
    let mut script = String::new();
    for line in printed.lines() {
        script += &format!("wait {}\n", line.trim());
    }
    assert!(script.lines().count() > 60, "{printed}");
    assert!(!printed.contains("  role "), "{printed}");
    assert_eq!(drive("Described", &script).0, Ok(()));

    // It's another element with each.
    for hint in ["One \"file\"", "All (even (hidden)) files"] {
        let button = format!("button \"Save\" hint {hint:?}");
        assert!(printed.contains(&button), "{printed}");
        let script = format!("click {button}\nwait {:?}", format!("Pressed {hint}"));
        assert_eq!(drive("Described", &script).0, Ok(()));
    }
}

#[test]
fn follows_the_window_in_use() {
    let [first, other, last] =
        ["first", "other", "last"].map(|name| output(&format!("driven-{name}.png")));
    let script = format!(
        r#"
click "Open"
screenshot {}
type "Second" "b"
click "First"
type "a"
screenshot {}
click "Close"
gone "Second"
type "c"
wait field "First" with "ac"
screenshot {}
"#,
        other.display(),
        first.display(),
        last.display()
    );
    assert_eq!(drive("TwoWindows", &script).0, Ok(()));
    let widths = [first, other, last].map(|path| Picture::open(&path).width());
    assert_eq!(widths, [200, 300, 200]);
}

#[test]
fn does_not_click_what_is_in_front() {
    let error = drive("Covered", "click \"Send\"").0.unwrap_err();
    assert!(error.contains("behind group \"Close the menu\""), "{error}");
    let script = r#"
type "Message" "Hello"
click "Close the menu"
click "Send"
wait "Sent"
wait field "Message" with "Hello"
"#;
    assert_eq!(drive("Covered", script).0, Ok(()));
}

#[test]
fn waits_until_there_are_any() {
    let script = "wait button \"Save\"\nwait slider";
    assert_eq!(drive("Described", script).0, Ok(()));
    let error = drive("Described", "click button \"Save\"").0.unwrap_err();
    assert!(error.contains("there are 2 of button \"Save\""), "{error}");
}

#[test]
fn says_what_goes_wrong_in_words() {
    let error = drive("Failing", "type \"Hello\"").0.unwrap_err();
    assert!(error.contains("no field has the keyboard"), "{error}");
    let error = drive("Failing", "screenshot /nowhere/a.png").0.unwrap_err();
    assert!(
        error.ends_with("/nowhere/a.png can't be saved: No such file or directory (os error 2)"),
        "{error}"
    );
}
