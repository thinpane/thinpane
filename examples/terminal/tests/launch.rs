//! Opens the terminal in a window, and runs something in its shell.
#![cfg(target_os = "linux")]

use std::{path::Path, process::Command};

use thinpane_testing::{App, Key, Query, Role::Terminal, State::Focused};

#[track_caller]
fn wait_for_text(app: &mut App, condition: impl Fn(&str) -> bool) {
    app.wait_for_elements(|elements| {
        let terminal = elements.find(Terminal);
        let content = terminal.and_then(|terminal| terminal.content.as_deref());
        content.is_some_and(&condition)
    });
}

#[test]
fn runs_a_shell() {
    let terminal = Path::new(env!("CARGO_BIN_EXE_terminal"));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    test_bundle::bundle(folder, "index.js", &terminal.with_file_name("index.bundle"));
    let mut command = Command::new(terminal);
    // Nothing of the user's own is read.
    command
        .env("SHELL", "/bin/sh")
        .env("HOME", env!("CARGO_TARGET_TMPDIR"));
    let mut app = App::launch(command, 800, 400, 1.0);
    app.wait_for_element(Query::from(Terminal).with(Focused));
    wait_for_text(&mut app, |text| text.ends_with("$ "));

    app.commit("echo $((6 * 7)); stty size; printf '\\033]0;working\\007'");
    app.press_key(&[], Key::Enter);
    wait_for_text(&mut app, |text| text.contains("\n42\n20 98\n"));
    app.wait_for_title("working");

    // Ctrl+C ends what runs, and the app closes with its shell.
    app.commit("sleep 1000");
    app.press_key(&[], Key::Enter);
    app.press_key(&[Key::Ctrl], Key::C);
    app.commit("echo on; exit");
    app.press_key(&[], Key::Enter);
    assert!(app.wait_until_ended().success());
}
