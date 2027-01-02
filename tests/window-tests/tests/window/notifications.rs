//! Checks what `@thinpane/notifications` does, on a desktop that isn't the user's.

use thinpane_testing::{App, Notification, Role::Button};

use crate::open;
#[cfg(debug_assertions)]
use crate::{development::open_other, output};

/// Does things one after the other, and checks how they end.
#[track_caller]
fn check(app: &mut App, expected: &[(&str, &str)]) {
    for (index, (action, result)) in expected.iter().enumerate() {
        app.click_on(Button.named(*action));
        app.wait_for_element(format!("{}. {action}: {result}", index + 1).as_str());
    }
}

fn titles(app: &App) -> Vec<String> {
    let shown = app.notifications().into_iter();
    shown.map(|notification| notification.title).collect()
}

#[test]
fn shows_notifications() {
    let mut app = open("Notifications", 500, 800);
    check(
        &mut app,
        &[
            ("Permission", "granted"),
            ("Full", "string"),
            ("Silent", "silent"),
            ("Replace", "same"),
        ],
    );
    let notification = |title: &str| Notification {
        app_name: "Notifications".to_owned(),
        app_id: Some("org.thinpane.window-tests".to_owned()),
        title: title.to_owned(),
        body: String::new(),
        image: None,
        sound: None,
        urgency: Some(1),
        buttons: Vec::new(),
    };
    assert_eq!(
        app.notifications(),
        [
            Notification {
                body: "1 < 2 &amp; <b>plain</b>".to_owned(),
                image: Some("file:///tmp/a%20picture.png".to_owned()),
                sound: Some(true),
                urgency: Some(2),
                ..notification("Full <b>")
            },
            Notification {
                sound: Some(false),
                urgency: Some(0),
                ..notification("Silent")
            },
            Notification {
                body: "text".to_owned(),
                ..notification("New")
            },
        ]
    );
}

#[test]
fn dismisses_notifications() {
    let mut app = open("Notifications", 500, 800);
    check(
        &mut app,
        &[
            // Nothing is there yet.
            ("Dismiss", "undefined"),
            ("Presented", "none"),
            ("Full", "string"),
            ("Replace", "same"),
            ("Silent", "silent"),
            ("Presented", "Full <b> {\"chat\":7}, New {}, Silent {}"),
            ("Dismiss", "undefined"),
        ],
    );
    assert_eq!(titles(&app), ["Full <b>", "Silent"]);

    // The app hears when the user does it.
    app.dismiss_notification("Silent");
    app.click_on(Button.named("Wait for one"));
    app.wait_for_element("8. Wait for one: Full <b> {\"chat\":7}");

    app.click_on(Button.named("Dismiss all"));
    app.wait_for_element("9. Dismiss all: undefined");
    assert!(app.notifications().is_empty());
}

#[test]
fn tells_what_the_user_clicks() {
    let mut app = open("Notifications", 500, 1000);
    check(
        &mut app,
        &[
            ("Categories", "message"),
            ("Unknown category", "unknown"),
            ("Message", "message"),
        ],
    );
    assert!(app.wait_for_notification("Unknown").buttons.is_empty());
    let message = app.wait_for_notification("Message");
    assert_eq!(message.buttons, ["Open", "Read", "Other"]);

    app.focus(false);
    app.click_notification_button("Message", "Read");
    app.wait_for_element("4. Clicked: message {\"chat\":7} read");
    assert!(!app.is_focused());
    assert_eq!(titles(&app), ["Unknown"]);

    app.click_notification("Unknown");
    app.wait_for_element("5. Clicked: unknown {} itself");
    assert!(app.is_focused());

    for (index, (button, action)) in [("Open", "open"), ("Other", "default")].iter().enumerate() {
        app.click_on(Button.named("Message"));
        app.wait_for_notification("Message");
        app.focus(false);
        app.click_notification_button("Message", button);
        let result = format!(
            "{}. Clicked: message {{\"chat\":7}} {action}",
            7 + index * 2
        );
        app.wait_for_element(result.as_str());
        assert!(app.is_focused());
    }
}

#[test]
#[cfg(debug_assertions)]
fn keeps_notifications_when_it_reloads() {
    let printed = output("reload-notifications.log");
    let mut app = open_other(
        "app/notifications.js",
        "Notifications",
        &printed,
        (500, 1000),
    );
    check(
        &mut app,
        &[("Categories", "message"), ("Message", "message")],
    );
    app.click_on(Button.named("Reload"));
    app.wait_until_gone("1. Categories: message");
    check(&mut app, &[("Presented", "Message {\"chat\":7}")]);
    app.click_notification_button("Message", "Read");
    app.wait_for_element("2. Clicked: message {\"chat\":7} read");
    assert!(app.close().success());
}

#[test]
fn says_what_it_cannot_show() {
    let mut app = open("Notifications", 500, 800);
    check(
        &mut app,
        &[
            ("Later", "Notifications can only be shown at once"),
            ("Web image", "Images of notifications have to be files"),
            (
                "Own sound",
                "Notifications can only have the sound \"default\"",
            ),
            (
                "Text button",
                "Buttons of notifications can't ask for a text",
            ),
        ],
    );
    assert!(app.notifications().is_empty());
}
