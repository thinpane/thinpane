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
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use test_compositor::App;

use crate::output;

#[cfg(debug_assertions)]
const GREEN: [u8; 3] = [0, 255, 0];
#[cfg(debug_assertions)]
const BLUE: [u8; 3] = [0, 0, 255];
#[cfg(debug_assertions)]
const RED: [u8; 3] = [255, 0, 0];
#[cfg(debug_assertions)]
const YELLOW: [u8; 3] = [255, 255, 0];

/// Opens it with a file for what it prints.
fn open(printed: &Path) -> App {
    open_other(
        "crates/window-tests/app/development.js",
        "Development",
        printed,
    )
}

fn open_other(entry: &str, name: &str, printed: &Path) -> App {
    let printed = File::create(printed).unwrap();
    let mut command = Command::new("node");
    command
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["js/start.js", entry])
        .arg(env!("CARGO_BIN_EXE_window-tests"))
        .args(["no-bundle.js", name])
        .stdout(printed.try_clone().unwrap())
        .stderr(printed);
    App::launch(command, 300, 100, 1.0)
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
fn says_where_errors_are() {
    let printed = output("error.log");
    let mut app = open(&printed);
    app.wait_for(|picture| picture.pixel(150, 50) == BLUE);
    app.click(150, 50);
    app.wait_for(|picture| picture.pixel(150, 50) == GREEN);
    app.click(150, 50);
    app.wait_for(|picture| picture.is_blank());
    app.close();

    let printed = fs::read_to_string(printed).unwrap();
    let count = |text| printed.matches(text).count();
    assert_eq!(count("error: Error: Something is wrong\n"), 1, "{printed}");
    assert_eq!(
        count(">  7 |   throw new Error('Something is wrong');\n"),
        1,
        "{printed}"
    );
    assert_eq!(
        count("at fail (crates/window-tests/app/development.js:7:"),
        1,
        "{printed}"
    );
    // React says which components a broken one is in.
    assert_eq!(count("doesn't exist\n"), 1, "{printed}");
    assert_eq!(
        count("at Broken (crates/window-tests/app/development.js:11:"),
        2,
        "{printed}"
    );
    assert_eq!(
        count("at Development (crates/window-tests/app/development.js:"),
        1,
        "{printed}"
    );
    // Neither its own code nor the app's makes React Native complain.
    assert_eq!(count("warning: "), 0, "{printed}");
}

/// A copy of an app, for as long as a test edits it. It has to be where Metro looks
/// for files, which `target` isn't. There's one at a time, because every running Metro
/// sees the edits.
#[cfg(debug_assertions)]
struct Copy {
    folder: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

#[cfg(debug_assertions)]
impl Copy {
    fn new() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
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

    fn open(&self, printed: &Path) -> App {
        open_other(
            "crates/window-tests/app/edited/index.js",
            "Refresh",
            printed,
        )
    }

    fn edit(&self, file: &str, old: &str, new: &str) {
        let path = self.folder.join(file);
        let source = fs::read_to_string(&path).unwrap();
        assert_eq!(source.matches(old).count(), 1);
        fs::write(path, source.replace(old, new)).unwrap();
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
fn wait_until_printed(printed: &Path, text: &str) {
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
    let mut app = copy.open(&printed);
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
    copy.edit("Colors.js", "return ((", "// A new line.\n  return (");
    copy.edit("Colors.js", "'#ffff00'", "'#0000ff'");
    let picture = app.wait_for(|picture| picture.pixel(150, 50) == BLUE);
    assert_eq!(picture.pixel(250, 50), GREEN);

    // Errors are found in the new file.
    copy.edit("Colors.js", "function fail", "\n\nfunction fail");
    copy.edit("Colors.js", "'#0000ff', last", "'#ffff00', last");
    app.wait_for(|picture| picture.pixel(150, 50) == YELLOW);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(250, 50) == RED);
    wait_until_printed(
        &printed,
        "at fail (crates/window-tests/app/edited/Colors.js:7:",
    );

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
fn recovers_from_errors_at_the_start() {
    let copy = Copy::new();
    copy.edit("Colors.js", "function fail", "missing();\nfunction fail");
    let printed = output("start.log");
    let mut app = copy.open(&printed);
    app.wait_for(|picture| picture.is_blank());
    wait_until_printed(&printed, "app/edited/Colors.js:4:");
    // The last thing that fails. Metro would forget edits from before that.
    wait_until_printed(&printed, "at runApplication");
    copy.edit("Colors.js", "missing();\n", "");
    app.wait_for(|picture| picture.pixel(250, 50) == BLUE);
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
