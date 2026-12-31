//! Checks what `@thinpane/secure-store` does, with a keyring that isn't the user's.

use thinpane_testing::{Answer, App, Keyring, Role::Button};

use crate::command;

fn open(keyring: &Keyring) -> App {
    App::launch_with_keyring(command("Secrets"), 400, 700, 1.0, keyring)
}

/// Does things one after the other, and checks how they end.
#[track_caller]
fn check(app: &mut App, expected: &[(&str, &str)]) {
    for (index, (action, result)) in expected.iter().enumerate() {
        app.click_on(Button.named(*action));
        app.wait_for_element(format!("{}. {action}: {result}", index + 1).as_str());
    }
}

#[test]
fn keeps_secrets() {
    let keyring = Keyring::default();
    let mut app = open(&keyring);
    check(
        &mut app,
        &[
            ("Available", "true"),
            ("Get", "null"),
            ("Delete", "done"),
            ("Set", "done"),
            ("Get", "new"),
            ("Long", "true"),
            ("Empty", "\"\""),
            ("Bad key", "Invalid key provided to SecureStore"),
            ("Bad value", "Invalid value provided to SecureStore"),
        ],
    );
    assert!(app.close().success());

    // Another app has its own.
    let mut command = command("Secrets");
    command.env("APP_ID", "org.thinpane.other");
    let mut other = App::launch_with_keyring(command, 400, 700, 1.0, &keyring);
    check(&mut other, &[("Get", "null"), ("Delete", "done")]);

    let mut app = open(&keyring);
    check(
        &mut app,
        &[("Get", "new"), ("Delete", "done"), ("Get", "null")],
    );
}

#[test]
fn asks_to_unlock() {
    let keyring = Keyring::default();
    check(&mut open(&keyring), &[("Set", "done")]);

    keyring.lock();
    let mut app = open(&keyring);
    app.click_on(Button.named("Get"));
    // It goes on while the user thinks about it.
    app.click_on(Button.named("Count 0"));
    app.wait_for_element(Button.named("Count 1"));
    app.answer_keyring(Answer::Cancel);
    app.wait_for_element("1. Get: ERR_SECURE_STORE_CANCELLED");
    app.click_on(Button.named("Delete"));
    app.answer_keyring(Answer::Cancel);
    app.wait_for_element("2. Delete: ERR_SECURE_STORE_CANCELLED");
    app.click_on(Button.named("Long"));
    app.answer_keyring(Answer::Cancel);
    app.wait_for_element("3. Long: ERR_SECURE_STORE_CANCELLED");

    app.click_on(Button.named("Get"));
    app.answer_keyring(Answer::Unlock);
    app.wait_for_element("4. Get: new");
}

#[test]
fn says_when_there_is_no_keyring() {
    check(
        &mut open(&Keyring::missing()),
        &[
            ("Available", "false"),
            ("Get", "ERR_SECURE_STORE_UNAVAILABLE"),
            ("Set", "ERR_SECURE_STORE_UNAVAILABLE"),
            ("Delete", "ERR_SECURE_STORE_UNAVAILABLE"),
        ],
    );
}
