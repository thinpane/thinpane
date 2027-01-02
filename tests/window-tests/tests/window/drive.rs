//! Checks what `thinpane drive` does with scripts.

use std::{
    fs,
    path::Path,
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
    thread::{self, JoinHandle},
    time::Duration,
};

use thinpane_testing::{Address, DriveOptions, Picture, Request, keep_open};

use crate::{command, output};

fn drive(app: &str, script: &str) -> (Result<(), String>, String) {
    let (result, printed, _) = drive_with_notes(app, script);
    (result, printed)
}

fn drive_with_notes(app: &str, script: &str) -> (Result<(), String>, String, String) {
    drive_command(command(app), options(), script)
}

/// Opens an app for one script.
pub fn drive_command(
    command: Command,
    options: DriveOptions,
    script: &str,
) -> (Result<(), String>, String, String) {
    let timeout = options.timeout;
    let session = Session::with(command, options, Duration::from_mins(1));
    let (result, printed, notes) = session.run_for(script, timeout);
    // It has closed already if it ended or never started.
    if let Some(closed) = session.ask(&Request::Stop).0 {
        assert_eq!(closed, Ok(()));
    }
    (result, printed, notes)
}

fn options() -> DriveOptions {
    // Tests run at the same time.
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    DriveOptions {
        size: Some((200, 500)),
        timeout: Duration::from_secs(5),
        log: output(&format!("drive-{number}.log")),
    }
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
    let expected = "line 2: click \"Disabled\"\nelement \"Disabled\" is disabled";
    assert_eq!(error, expected);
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
fn uses_the_mouse() {
    let script = r#"
hover button "Save"
wait "Nothing to save"
right-click button "More"
wait "Button 2"
gone "Nothing to save"
drag "Edge at 50" by 60 0
wait "Edge at 110"
drag separator by -30 5
wait "Edge at 20"
drag "a.txt" to list "Files"
wait "Lifted and dropped"
right-click field "Message"
wait menu item "Paste"
key escape
gone menu
"#;
    let (result, printed) = drive("Mouse", script);
    assert_eq!(result, Ok(()));
    assert_eq!(printed, "");
    // It can't scroll into view what it drags to.
    let error = drive("Mouse", "drag \"a.txt\" to \"Four\"").0.unwrap_err();
    assert!(error.contains("\"Four\""), "{error}");
}

#[test]
fn leaves_the_mouse_between_scripts() {
    let session = Session::open("Mouse", Duration::from_mins(1));
    assert_eq!(session.run("hover \"Save\"").0, Ok(()));
    thread::sleep(Duration::from_millis(500));
    let (result, printed, _) = session.run("elements text \"Nothing to save\"");
    assert_eq!(result, Ok(()));
    assert_eq!(printed, "text \"Nothing to save\"\n");
    assert_eq!(session.ask(&Request::Stop).0, Some(Ok(())));
}

#[test]
fn goes_on_in_a_pause() {
    let error = drive("FailingLater", "click \"Throw later\"\npause 1").0;
    assert!(error.unwrap_err().contains("Something is wrong"));
}

#[test]
fn says_when_the_mouse_changes_nothing() {
    let used = |script: &str| {
        let (result, printed) = drive("Mouse", script);
        assert_eq!(result, Ok(()));
        printed
    };
    assert_eq!(used("scroll list \"Rows\" 1\nscroll list \"Rows\" -1"), "");
    let nothing = "no element changed\n";
    // It gets the keyboard, which isn't what it's about.
    assert_eq!(used("drag field \"Message\" by 5 0"), nothing);
    // Nor is what's under the mouse at the end, which stays there.
    let script = "drag \"Nothing\" by 0 20\nwait \"Nothing to save\"";
    assert_eq!(used(script), nothing);
    assert_eq!(used("scroll field \"Message\" 3"), nothing);
    // At the end.
    assert_eq!(
        used("scroll list \"Rows\" 9\nscroll list \"Rows\" 1"),
        nothing
    );
}

#[test]
fn waits_until_there_are_any() {
    let script = "wait button \"Save\"\nwait slider";
    assert_eq!(drive("Described", script).0, Ok(()));
}

#[test]
fn says_only_what_helps() {
    let session = Session::open("Described", Duration::from_mins(1));
    let fail = |script: &str| {
        let error = session.run(script).0.unwrap_err();
        error.split_once('\n').unwrap().1.to_owned()
    };
    assert_eq!(
        fail("click button \"Save\""),
        "there are 2 of button \"Save\":\n  \
         button \"Save\" #1 (hint \"One \\\"file\\\"\")\n  \
         button \"Save\" #2 (hint \"All (even (hidden)) files\")"
    );
    let third = fail("click button \"Save\" #3");
    assert!(
        third.starts_with("there's no button \"Save\" #3, only 2:\n"),
        "{third}"
    );
    assert_eq!(
        fail("click \"A sliders\""),
        "there's no element \"A sliders\". The closest are:\n  slider \"A slider\""
    );
    let nothing = fail("wait \"Unlike them\"");
    assert!(nothing.contains(". `elements` prints the "), "{nothing}");
    assert_eq!(nothing.lines().count(), 1);

    let (result, printed, _) = session.run("elements slider \"Volume\"");
    assert_eq!(result, Ok(()));
    assert_eq!(printed, "slider \"Volume\" -5\nslider \"Volume\" 40\n");
    let (_, printed, _) = session.run("elements window");
    assert!(printed.lines().count() > 60, "{printed}");

    // The app says nothing about what's behind.
    let behind = drive("AccessibleDialog", "click \"Behind\"").0.unwrap_err();
    let dialog = "dialog \"Pick one\" modal is in front of the rest of the window.";
    assert!(behind.contains(dialog), "{behind}");

    // Little can be printed at once.
    let few = drive("Failing", "click \"Nothing\"").0.unwrap_err();
    assert!(
        few.contains("The windows have:\nwindow \"Failing\""),
        "{few}"
    );
}

#[test]
fn says_what_goes_wrong_in_words() {
    let error = drive("Failing", "type \"Hello\"").0.unwrap_err();
    assert!(
        error.contains("no field or terminal has the keyboard"),
        "{error}"
    );
    let error = drive("Failing", "screenshot /nowhere/a.png").0.unwrap_err();
    assert!(
        error.ends_with("/nowhere/a.png can't be saved: No such file or directory (os error 2)"),
        "{error}"
    );
}

/// An app that stays open, which is in another process with `thinpane drive start`.
struct Session {
    address: Address,
    keeper: Option<JoinHandle<()>>,
}

impl Session {
    fn open(app: &str, idle: Duration) -> Self {
        Self::with(command(app), options(), idle)
    }

    fn with(command: Command, options: DriveOptions, idle: Duration) -> Self {
        let address = Address::new(&options.log);
        let listener = address.listen().unwrap().unwrap();
        let keeper = thread::spawn(move || {
            keep_open(&listener, command, &options, idle).unwrap();
        });
        Self {
            address,
            keeper: Some(keeper),
        }
    }

    /// Returns what came of it, if the app is open, with what the script prints and the notes.
    fn ask(&self, request: &Request) -> (Option<Result<(), String>>, String, String) {
        let (mut printed, mut notes) = (Vec::new(), Vec::new());
        let result = self.address.ask(request, &mut printed, &mut notes);
        let [printed, notes] = [printed, notes].map(|text| String::from_utf8(text).unwrap());
        (result.unwrap(), printed, notes)
    }

    fn run(&self, script: &str) -> (Result<(), String>, String, String) {
        self.run_for(script, Duration::from_secs(1))
    }

    fn run_for(&self, script: &str, timeout: Duration) -> (Result<(), String>, String, String) {
        let (result, printed, notes) = self.ask(&Request::Run {
            script: script.to_owned(),
            timeout,
        });
        (result.unwrap(), printed, notes)
    }

    fn wait_until_closed(&mut self) {
        self.keeper.take().unwrap().join().unwrap();
        let (result, ..) = self.ask(&Request::Stop);
        assert_eq!(result, None);
    }
}

#[test]
fn keeps_apps_open_between_scripts() {
    let mut session = Session::open("TwoWindows", Duration::from_mins(1));
    assert_eq!(session.run("type \"First\" \"a\"").0, Ok(()));
    // One that fails changes nothing for the next.
    let error = session.run("click \"Nothing\"\nclick \"Open\"").0;
    assert!(error.unwrap_err().starts_with("line 1: click \"Nothing\""));
    let error = session.run("jump").0.unwrap_err();
    assert!(error.contains("the commands are"), "{error}");
    let (result, printed, _) = session.run("type \"b\"\nelements");
    assert_eq!(result, Ok(()));
    assert!(printed.contains("field \"First\" focused with \"ab\""));
    assert!(!printed.contains("Second"), "{printed}");

    let error = session.ask(&Request::Replace).0.unwrap().unwrap_err();
    assert!(error.contains("already open"), "{error}");
    assert!(session.address.listen().unwrap().is_none());
    assert_eq!(session.ask(&Request::Stop).0, Some(Ok(())));
    session.wait_until_closed();
}

#[test]
fn goes_on_after_errors() {
    let session = Session::open("Failing", Duration::from_mins(1));
    let (result, _, notes) = session.run("click \"Complain\"");
    assert_eq!(result, Ok(()));
    assert!(notes.starts_with("Logged 1 error: "), "{notes}");
    let (result, _, notes) = session.run("click \"Throw\"");
    let error = result.unwrap_err();
    assert_eq!(error.matches("Something is wrong").count(), 1, "{error}");
    assert!(!notes.contains("Something is wrong"), "{notes}");
    assert!(!notes.contains("error"), "{notes}");
    // It's only told once.
    let (result, printed, notes) = session.run("elements");
    assert_eq!(result, Ok(()));
    assert!(printed.contains("button \"Throw\""), "{printed}");
    assert_eq!(notes, "");
    assert_eq!(session.ask(&Request::Stop).0, Some(Ok(())));
}

#[test]
fn tells_errors_from_between_scripts() {
    let session = Session::open("FailingLater", Duration::from_mins(1));
    let fail_later = || {
        assert_eq!(session.run("click \"Throw later\"").0, Ok(()));
        thread::sleep(Duration::from_secs(1));
    };
    let told = "Since the last script, the app didn't catch an error:\n";
    let reason = "may be because of the error above.";
    fail_later();
    let (result, printed, notes) = session.run("elements");
    assert_eq!(result, Ok(()));
    assert!(printed.contains("button \"Throw later\""), "{printed}");
    assert!(notes.starts_with(told), "{notes}");
    assert_eq!(notes.matches("Something is wrong").count(), 1, "{notes}");

    fail_later();
    let (result, _, notes) = session.run("click \"Nothing\"");
    assert!(notes.starts_with(told), "{notes}");
    assert!(result.unwrap_err().ends_with(reason));
    let (result, _, notes) = session.run("click \"Nothing\"");
    assert_eq!(notes, "");
    assert!(!result.unwrap_err().contains(reason));
}

#[test]
fn says_how_the_log_ends_if_the_app_does() {
    let (result, _, notes) = drive_with_notes("Ending", "click \"End\"\ngone \"End\"\nelements");
    let error = result.unwrap_err();
    assert!(error.contains("\nThe log ends with:\n"), "{error}");
    assert!(error.contains("\nThe end\n"), "{error}");
    assert!(notes.starts_with("Logged "), "{notes}");

    // Nor does it start without its script.
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.args(["/nowhere", "Ending"]);
    let error = drive_command(command, options(), "").0.unwrap_err();
    assert!(error.starts_with("the app didn't start"), "{error}");
    assert!(error.contains("/nowhere"), "{error}");
}

#[test]
fn says_when_an_app_that_was_open_has_ended() {
    let mut session = Session::open("Ending", Duration::from_mins(1));
    // It ends after the script.
    assert_eq!(session.run("click \"End\"").0, Ok(()));
    thread::sleep(Duration::from_secs(1));
    let error = session.run("elements").0.unwrap_err();
    assert!(error.contains("the app has ended"), "{error}");
    assert!(error.contains("\nThe log ends with:\n"), "{error}");
    assert!(error.contains("\nThe end\n"), "{error}");
    session.wait_until_closed();

    // Another can open instead.
    let mut session = Session::open("Ending", Duration::from_mins(1));
    assert_eq!(session.run("click \"End\"").0, Ok(()));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(session.ask(&Request::Replace).0, Some(Ok(())));
    session.wait_until_closed();
}

#[test]
fn closes_apps_that_nobody_uses() {
    let mut session = Session::open("TwoWindows", Duration::from_millis(500));
    assert_eq!(session.run("wait \"First\"").0, Ok(()));
    session.wait_until_closed();
}

/// Apps get the versions that are tested here.
#[test]
fn has_the_same_dependencies_in_apps() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let driver = root.join("packages/thinpane/js/driver");
    let help =
        "To fix it, copy Cargo.lock to packages/thinpane/js/driver, and run `cargo tree` there";
    // It fails if Cargo would change the file.
    let tree = Command::new(env!("CARGO"))
        .current_dir(&driver)
        .args(["tree", "--locked"])
        .output()
        .unwrap();
    let problem = String::from_utf8_lossy(&tree.stderr);
    assert!(tree.status.success(), "{problem}\n{help}");

    let packages = |folder: &Path| {
        let lock = fs::read_to_string(folder.join("Cargo.lock")).unwrap();
        // Their names and versions.
        let packages = lock.split("[[package]]\n").skip(1);
        let packages =
            packages.map(|package| package.lines().take(2).collect::<Vec<_>>().join(" "));
        packages.collect::<Vec<_>>()
    };
    let tested = packages(&root);
    for package in packages(&driver) {
        let is_driver = package.contains("\"thinpane-driver\"");
        assert!(
            is_driver || tested.contains(&package),
            "{package} isn't tested. {help}"
        );
    }
}
