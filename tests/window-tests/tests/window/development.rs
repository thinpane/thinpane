//! Runs an app in development mode, with Metro next to it.
//!
//! Release builds don't have that mode, which `cargo test --release` checks.

use std::{
    fs::{self, File},
    path::Path,
    process::Command,
};
#[cfg(debug_assertions)]
use std::{
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use thinpane_testing::App;
#[cfg(debug_assertions)]
use thinpane_testing::{DriveOptions, Key, Picture};

#[cfg(debug_assertions)]
use crate::assert_picture;
use crate::drive::drive_command;
use crate::output;

#[cfg(debug_assertions)]
const GREEN: [u8; 3] = [0, 255, 0];
#[cfg(debug_assertions)]
const BLUE: [u8; 3] = [0, 0, 255];
#[cfg(debug_assertions)]
const RED: [u8; 3] = [255, 0, 0];
#[cfg(debug_assertions)]
const YELLOW: [u8; 3] = [255, 255, 0];

/// Whether an error covers the window, which has a bar of this color at the top.
#[cfg(debug_assertions)]
fn shows_error(picture: &Picture) -> bool {
    picture.pixel(150, 3) == FATAL
}
#[cfg(debug_assertions)]
const FATAL: [u8; 3] = [243, 83, 105];
/// Behind why the app doesn't start.
#[cfg(debug_assertions)]
const BACKGROUND: [u8; 3] = [51, 51, 51];
/// What tells about errors that don't cover the window.
#[cfg(debug_assertions)]
const BAR: [u8; 3] = [51, 51, 51];

/// Whether it says why the app doesn't start.
#[cfg(debug_assertions)]
fn shows_problem(picture: &Picture) -> bool {
    picture.pixel(5, 5) == BACKGROUND
}

/// Opens it with a file for what it prints.
fn open(printed: &Path) -> App {
    open_other("app/development.js", "Development", printed, (300, 100))
}

pub fn open_other(entry: &str, name: &str, printed: &Path, (width, height): (i32, i32)) -> App {
    App::launch(command(entry, name, printed), width, height, 1.0)
}

fn command(entry: &str, name: &str, printed: &Path) -> Command {
    let printed = File::create(printed).unwrap();
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts/fonts.conf");
    let mut command = Command::new("node");
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([test_bundle::CLI, "start", entry])
        .arg(env!("CARGO_BIN_EXE_window-tests"))
        .args(["no-bundle.js", name])
        .env("FONTCONFIG_FILE", fonts)
        .env("REACT_EDITOR", output("code"))
        .stdout(printed.try_clone().unwrap())
        .stderr(printed);
    command
}

#[test]
#[cfg(debug_assertions)]
fn reloads_in_the_same_window() {
    let mut app = open(&output("reload.log"));
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.click(250, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    // The new app works too.
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    assert_eq!(app.opened_windows(), 1);
    assert!(app.close().success());
}

#[test]
#[cfg(debug_assertions)]
fn closes_other_windows_to_reload() {
    let printed = output("reload-windows.log");
    let entry = "app/development_windows.js";
    let mut app = open_other(entry, "ReloadingWindow", &printed, (300, 100));
    for other in 1..=2 {
        app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
        app.click(50, 50);
        app.use_window(other);
        app.wait_for(|picture| picture.pixel(50, 50) == RED);
        app.click(50, 50);
        app.wait_until_closed();
        app.use_window(0);
    }
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    assert_eq!(app.opened_windows(), 3);
    assert!(app.close().success());
}

#[test]
#[cfg(debug_assertions)]
fn shows_errors_of_other_windows() {
    let _turn = take_turn();
    let printed = output("other-window-errors.log");
    let entry = "app/development_windows.js";
    let mut app = open_other(entry, "FailingWindow", &printed, (300, 200));
    app.allow_errors();
    app.use_window(1);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(200, 252) == BAR);
    // What's above the bar still works.
    app.click(350, 50);
    app.use_window(0);
    app.wait_for_attention();
    app.wait_for(shows_error);
}

#[test]
#[cfg(debug_assertions)]
fn says_where_errors_are() {
    let _turn = take_turn();
    let printed = output("error.log");
    let mut app = open(&printed);
    app.allow_errors();
    app.wait_for(|picture| picture.pixel(150, 50) == BLUE);
    app.click(150, 50);
    app.wait_for(shows_error);
    app.press_key(&[], Key::Escape);
    app.wait_for(|picture| picture.pixel(150, 3) == GREEN);
    app.click(150, 3);
    app.wait_for(shows_error);
    app.close();

    let printed = fs::read_to_string(printed).unwrap();
    let count = |text| printed.matches(text).count();
    assert_eq!(count("error: Error: Something is wrong\n"), 1, "{printed}");
    assert_eq!(
        count(">  7 |   throw new Error('Something is wrong');\n"),
        1,
        "{printed}"
    );
    assert_eq!(count("at fail (app/development.js:7:"), 1, "{printed}");
    // React says which components a broken one is in.
    assert_eq!(count("doesn't exist\n"), 1, "{printed}");
    assert_eq!(count("at Broken (app/development.js:11:"), 2, "{printed}");
    assert_eq!(count("at Development (app/development.js:"), 1, "{printed}");
    // Only the app's own code is shown.
    assert_eq!(count("node_modules"), 0, "{printed}");
    assert_eq!(count("http:"), 0, "{printed}");
    // Neither its own code nor the app's makes React Native complain.
    assert_eq!(count("warning: "), 0, "{printed}");
}

#[test]
#[cfg(debug_assertions)]
fn shows_errors_in_the_window() {
    let _turn = take_turn();
    // Stands in for the editor, and writes what it's asked to open.
    let opened = output("code.opened");
    let _ = fs::remove_file(&opened);
    let editor = output("code");
    fs::write(&editor, "#!/bin/sh\necho \"$@\" > \"$0.opened\"\n").unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();

    let mut app = open_other(
        "app/errors.js",
        "Errors",
        &output("window-errors.log"),
        (800, 600),
    );
    app.allow_errors();
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    // Its images come from Metro, a moment later.
    let is_light = |picture: &Picture, x, y| picture.pixel(x, y)[1] > 200;
    app.click(50, 50);
    app.wait_for(|picture| is_light(picture, 678, 552));
    app.click(300, 50);
    let picture =
        app.wait_for(|picture| is_light(picture, 678, 498) && is_light(picture, 678, 552));
    assert_picture("ErrorBars", &picture);

    app.click(500, 50);
    let picture = app.wait_for(|picture| {
        shows_error(picture)
            && picture.pixel(15, 300) == BAR
            && is_light(picture, 23, 24)
            && is_light(picture, 777, 24)
    });
    assert_picture("ErrorScreen", &picture);
    // The name of the file, below its code.
    app.click(400, 351);
    app.run_until(
        || fs::read_to_string(&opened).is_ok_and(|opened| opened.ends_with('\n')),
        || "the editor never opened".to_owned(),
    );
    let opened = fs::read_to_string(&opened).unwrap();
    assert!(
        opened.ends_with("tests/window-tests/app/errors.js:18:1\n"),
        "{opened}"
    );
    // What's behind it can't be clicked.
    app.click(700, 50);
    app.press_key(&[], Key::Escape);
    let picture = app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    assert_eq!(picture.pixel(400, 552), BAR);

    // It also shows when there's no app left. "Dismiss" is on the left.
    app.click(700, 50);
    app.wait_for(shows_error);
    app.click(130, 575);
    app.wait_for(shows_error);
    app.press_key(&[], Key::Escape);
    app.wait_for(Picture::is_blank);
}

/// Asks for them like React Native does when a file in an error is clicked.
#[test]
#[cfg(debug_assertions)]
fn opens_files_of_the_whole_workspace() {
    let folder = output("workspace-editor");
    fs::create_dir_all(&folder).unwrap();
    let opened = folder.join("code.opened");
    let _ = fs::remove_file(&opened);
    let editor = folder.join("code");
    fs::write(&editor, "#!/bin/sh\necho \"$@\" >> \"$0.opened\"\n").unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();

    let package = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/svg/package.json")
        .canonicalize()
        .unwrap();
    // Stands in for the app.
    let script = "
        const url = new URL('/open-stack-frame', process.env.THINPANE_DEV_URL);
        const headers = {'content-type': 'application/json'};
        (async () => {
          for (const file of process.argv.slice(1)) {
            const body = JSON.stringify({file, lineNumber: 3});
            await fetch(url, {method: 'POST', headers, body});
          }
        })();";
    let ended = Command::new("node")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([test_bundle::CLI, "start", "app/errors.js"])
        .args(["node", "-e", script, "/etc/hostname"])
        .arg(&package)
        .env("REACT_EDITOR", &editor)
        .output()
        .unwrap();
    assert!(ended.status.success(), "{ended:?}");
    let printed = String::from_utf8(ended.stdout).unwrap();
    assert!(printed.contains("/etc/hostname isn't opened"), "{printed}");
    // The editor runs on its own.
    let deadline = Instant::now() + Duration::from_secs(10);
    let has_opened = || fs::read_to_string(&opened).is_ok_and(|opened| opened.ends_with('\n'));
    while !has_opened() {
        assert!(Instant::now() < deadline, "the editor never opened");
        thread::sleep(Duration::from_millis(10));
    }
    let opened = fs::read_to_string(&opened).unwrap();
    assert!(!opened.contains("hostname"), "{opened}");
    let place = format!("{}:3:1\n", package.display());
    assert!(opened.ends_with(&place), "{opened}");
}

/// Waits for the tests that edit files or show errors. Every running Metro sees the
/// edits, which clear the errors in its app.
#[cfg(debug_assertions)]
fn take_turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A copy of an app, for as long as a test edits it. It has to be where Metro looks
/// for files, which `target` isn't.
#[cfg(debug_assertions)]
struct Copy {
    folder: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

#[cfg(debug_assertions)]
impl Copy {
    fn new() -> Self {
        let turn = take_turn();
        let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("app");
        let folder = app.join("edited");
        fs::create_dir_all(&folder).unwrap();
        for file in ["index.js", "Colors.js"] {
            fs::copy(app.join("refresh").join(file), folder.join(file)).unwrap();
        }
        Self {
            folder,
            _turn: turn,
        }
    }

    fn open(&self, printed: &Path, size: (i32, i32)) -> App {
        let entry = "app/edited/index.js";
        let mut app = open_other(entry, "Refresh", printed, size);
        app.allow_errors();
        app
    }

    fn edit(&self, file: &str, old: &str, new: &str) {
        let path = self.folder.join(file);
        let source = fs::read_to_string(&path).unwrap();
        assert_eq!(source.matches(old).count(), 1);
        // In one go, or Metro may see two changes.
        let edited = output("edited.js");
        fs::write(&edited, source.replace(old, new)).unwrap();
        fs::rename(edited, path).unwrap();
    }
}

#[cfg(debug_assertions)]
impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[cfg(debug_assertions)]
#[track_caller]
pub fn wait_until_printed(printed: &Path, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !fs::read_to_string(printed).unwrap().contains(text) {
        assert!(Instant::now() < deadline, "it never printed `{text}`");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
#[cfg(debug_assertions)]
fn follows_edits() {
    let copy = Copy::new();
    let printed = output("edits.log");
    let mut app = copy.open(&printed, (300, 100));
    app.wait_for(|picture| picture.pixel(250, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(250, 50) == GREEN);

    // The app keeps its state.
    copy.edit("Colors.js", "'#ff0000'", "'#ffff00'");
    let picture = app.wait_for(|picture| picture.pixel(150, 50) == YELLOW);
    assert_eq!(picture.pixel(250, 50), GREEN);

    // It also does while a file has a mistake.
    copy.edit("Colors.js", "return (", "return ((");
    wait_until_printed(&printed, "SyntaxError");
    app.wait_for(shows_error);
    copy.edit("Colors.js", "return ((", "// A new line.\n  return (");
    copy.edit("Colors.js", "'#ffff00'", "'#0000ff'");
    let picture = app.wait_for(|picture| picture.pixel(150, 50) == BLUE);
    assert_eq!(picture.pixel(250, 50), GREEN);

    // Errors are found in the new file.
    copy.edit("Colors.js", "function fail", "\n\nfunction fail");
    copy.edit("Colors.js", "'#0000ff', last", "'#ffff00', last");
    app.wait_for(|picture| picture.pixel(150, 50) == YELLOW);
    app.click(50, 50);
    app.wait_for(shows_error);
    app.press_key(&[], Key::Escape);
    app.wait_for(|picture| picture.pixel(250, 3) == RED);
    wait_until_printed(&printed, "at fail (app/edited/Colors.js:7:");

    // An app that broke is back once it's fixed.
    copy.edit("Colors.js", "return (", "missing();\n  return (");
    app.wait_for(shows_error);
    copy.edit("Colors.js", "missing();\n", "");
    app.wait_for(|picture| picture.pixel(150, 50) == YELLOW);

    // React can't update this file, so the app starts again.
    copy.edit("index.js", "#ff0000", "#00ff00");
    let picture = app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    assert_eq!(picture.pixel(250, 50), BLUE);
    assert_eq!(app.opened_windows(), 1);
    app.close();

    let printed = fs::read_to_string(printed).unwrap();
    assert_eq!(printed.matches("SyntaxError").count(), 1, "{printed}");
}

#[test]
#[cfg(debug_assertions)]
fn says_why_an_app_does_not_start() {
    let copy = Copy::new();
    let printed = output("start.log");

    // Metro can't make the script.
    copy.edit("Colors.js", "return (", "return ((");
    let mut app = copy.open(&printed, (700, 300));
    let picture = app.wait_for(shows_problem);
    assert_picture("SyntaxProblem", &picture);
    app.maximize(true);
    app.wait_for(|picture| {
        picture.width() != 700 && picture.pixel(picture.width() - 5, 5) == BACKGROUND
    });
    app.maximize(false);
    let picture = app.wait_for(|picture| picture.width() == 700);

    // The script fails.
    copy.edit("Colors.js", "return ((", "return (");
    copy.edit("Colors.js", "function fail", "missing();\nfunction fail");
    let picture = app.wait_for(|new| shows_problem(new) && *new != picture);
    assert_picture("StartProblem", &picture);

    copy.edit("Colors.js", "missing();\n", "");
    app.wait_for(|picture| picture.pixel(600, 150) == BLUE);
    // The app works, and has Fast Refresh.
    app.click(150, 150);
    app.wait_for(|picture| picture.pixel(600, 150) == GREEN);
    copy.edit("Colors.js", "'#ff0000'", "'#ffff00'");
    let picture = app.wait_for(|picture| picture.pixel(350, 150) == YELLOW);
    assert_eq!(picture.pixel(600, 150), GREEN);

    assert_eq!(app.opened_windows(), 1);
    app.close();

    let printed = fs::read_to_string(printed).unwrap();
    assert!(printed.contains("app/edited/Colors.js:4:"), "{printed}");
    assert!(!printed.contains("has not been registered"), "{printed}");
}

#[test]
#[cfg(debug_assertions)]
fn scripts_say_why_an_app_does_not_start() {
    let copy = Copy::new();
    copy.edit("Colors.js", "return (", "return ((");
    let entry = "app/edited/index.js";
    let log = output("driven.log");
    let command = command(entry, "Refresh", &log);
    let options = DriveOptions {
        size: None,
        timeout: Duration::from_secs(5),
        log: log.clone(),
    };
    let start = Instant::now();
    let error = drive_command(command, options, "elements").0.unwrap_err();
    assert!(error.starts_with("the app didn't start\n"), "{error}");
    let place = "app/edited/Colors.js: Unexpected token, expected \",\" (25:3)";
    assert!(error.contains(place), "{error}");
    // Nothing of it runs any more, to print more about that.
    let logged = fs::read_to_string(log).unwrap();
    assert!(!logged.contains("Metro"), "{logged}");
    // It doesn't wait for a window with something in it.
    assert!(start.elapsed() < Duration::from_secs(30));
}

#[test]
#[cfg(debug_assertions)]
fn scripts_fail_with_errors_but_not_with_messages() {
    let log = output("rejected.log");
    let mut command = command("app/driven.js", "FailingLater", &log);
    // Messages would be over the app without it, in a group.
    command.env("THINPANE_TESTING", "1");
    let options = DriveOptions {
        size: None,
        timeout: Duration::from_secs(10),
        log: log.clone(),
    };
    // React Native shows and tells them a moment later.
    let script = r#"
click "Complain"
pause 2
gone containing "Not so bad"
click "Reject"
gone "Reject"
"#;
    let error = drive_command(command, options, script).0.unwrap_err();
    assert!(error.contains("the app doesn't catch an error"), "{error}");
    assert!(error.contains("Something is wrong"), "{error}");
    let source = include_str!("../../app/driven.js");
    let is_place = |line: &str| line.contains("throw new Error('Something is wrong')");
    let line = source.lines().position(is_place).unwrap() + 1;
    let place = format!("at fail (app/driven.js:{line}:18)");
    assert!(error.contains(&place), "{error}");
    assert!(fs::read_to_string(log).unwrap().contains("Not so bad"));
}

#[test]
#[cfg(debug_assertions)]
fn shows_the_title_bar_of_the_system_without_an_app() {
    let copy = Copy::new();
    copy.edit("Colors.js", "return (", "return ((");
    let mut app = open_other(
        "app/edited/index.js",
        "TitleBarRefresh",
        &output("title_bar.log"),
        (300, 100),
    );
    app.allow_errors();
    app.wait_for(shows_problem);
    app.wait_for_title_bar(true);
    copy.edit("Colors.js", "return ((", "return (");
    app.wait_for(|picture| picture.pixel(250, 50) == BLUE);
    app.wait_for_title_bar(false);
}

#[test]
#[cfg(debug_assertions)]
fn has_our_title_bar_without_an_app() {
    let copy = Copy::new();
    copy.edit("Colors.js", "return (", "return ((");
    let open = |printed| {
        let entry = "app/edited/index.js";
        let command = command(entry, "TitleBarRefresh", &output(printed));
        let mut app = App::launch_without_title_bars(command, Some((300, 100)), 1.0);
        app.allow_errors();
        app.wait_for(|picture| {
            picture.pixel(5, 40) == BACKGROUND && picture.pixel(5, 20) != BACKGROUND
        });
        app
    };
    let mut app = open("default_title_bar.log");
    app.click(290, 10);
    assert!(app.wait_until_ended().success());

    let mut app = open("no_default_title_bar.log");
    copy.edit("Colors.js", "return ((", "return (");
    // The app has its own.
    app.wait_for(|picture| picture.pixel(250, 50) == BLUE && picture.pixel(250, 16) == BLUE);
}

#[test]
#[cfg(not(debug_assertions))]
fn is_not_in_release_builds() {
    let printed = output("release.log");
    assert!(!open(&printed).wait_until_ended().success());
    let printed = fs::read_to_string(printed).unwrap();
    assert!(
        printed.contains("failed to read the bundle no-bundle.js"),
        "{printed}"
    );
}
