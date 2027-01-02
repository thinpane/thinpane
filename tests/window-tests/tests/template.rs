//! Makes an app from the template the way a user does, outside of this repository, and
//! opens it.
#![cfg(target_os = "linux")]

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use thinpane_testing::App;

const SHAPE: &str = r##"<Svg width={20} height={20}>
        <Rect width={20} height={20} fill={Paths.document.exists ? '#00ff00' : '#ff0000'} />
      </Svg>
      <Button"##;
const SHAPE_COLOR: [u8; 3] = [0, 0xff, 0];
/// The color of `Button`.
const BUTTON: [u8; 3] = [0x1c, 0x71, 0xd8];

fn run(command: &mut Command) {
    let status = command.status().unwrap();
    assert!(status.success(), "{command:?} failed");
}

/// They only have to be installed.
fn use_packages(app: &Path) {
    let replace = |file: &str, old: &str, new: &str| {
        let file = app.join(file);
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains(old), "{} has no {old}", file.display());
        fs::write(&file, content.replacen(old, new, 1)).unwrap();
    };
    replace(
        "App.tsx",
        "import",
        "import * as Clipboard from '@thinpane/clipboard';\nimport {Paths} from '@thinpane/file-system';\nimport * as Notifications from '@thinpane/notifications';\nimport * as SecureStore from '@thinpane/secure-store';\nimport * as SQLite from '@thinpane/sqlite';\nimport {Rect, Svg} from 'react-native-svg';\nimport",
    );
    replace("App.tsx", "<Button", SHAPE);
    replace(
        "App.tsx",
        "<Button",
        r#"<Button title="Copy" onPress={() => Clipboard.setStringAsync('a')} />
      <Button title="Save" onPress={() => SecureStore.setItemAsync('a', 'b')} />
      <Button title="Tell" onPress={() => Notifications.scheduleNotificationAsync({content: {title: 'a'}, trigger: null})} />
      <Button title="Open" onPress={() => SQLite.openDatabaseAsync('a.db')} />
      <Button"#,
    );
    replace(
        "App.tsx",
        "<Svg",
        "<Text style={{cursor: 'zoom-in'}}>{decodeURI(Paths.document.uri)}</Text>\n      <Svg",
    );
}

#[test]
#[ignore = "takes minutes, as it compiles React Native again"]
fn opens() {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let outputs = Path::new(env!("CARGO_TARGET_TMPDIR"));
    // Inside the repository, it would find our packages.
    let folder = env::temp_dir().join("thinpane-template");
    let app = folder.join("some-app");
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir(&folder).unwrap();

    for package in [
        "clipboard",
        "file-system",
        "notifications",
        "secure-store",
        "sqlite",
        "svg",
        "thinpane",
    ] {
        // npm would leave in the versions that only pnpm knows.
        run(Command::new("pnpm")
            .current_dir(packages.join(package))
            .args(["pack", "--pack-destination"])
            .arg(&folder));
    }
    run(Command::new("node")
        .arg(packages.join("create-thinpane/index.js"))
        .arg(&app)
        .arg("--no-install"));
    // Nothing is installed yet.
    let linked = Command::new("node")
        .current_dir(&app)
        .arg(packages.join("thinpane/js/cli.js"))
        .arg("link")
        .output()
        .unwrap();
    assert!(!linked.status.success());
    assert_eq!(
        String::from_utf8(linked.stderr).unwrap(),
        "`react` is in package.json, but it isn't installed. Install the app's packages first, \
         like with `npm install`.\n"
    );
    // It isn't published yet.
    run(Command::new("npm")
        .current_dir(&app)
        .arg("install")
        .args(
            [
                "thinpane-0.0.0.tgz",
                "thinpane-clipboard-0.0.0.tgz",
                "thinpane-file-system-0.0.0.tgz",
                "thinpane-notifications-0.0.0.tgz",
                "thinpane-secure-store-0.0.0.tgz",
                "thinpane-sqlite-0.0.0.tgz",
                "thinpane-svg-0.0.0.tgz",
            ]
            .map(|name| folder.join(name)),
        )
        .arg("react-native-svg@15.16.2"));
    use_packages(&app);
    run(Command::new("npx").current_dir(&app).arg("tsc"));

    let linked = Command::new("npx")
        .current_dir(&app)
        .args(["thinpane", "link"])
        .stderr(Stdio::inherit())
        .output()
        .unwrap();
    assert!(linked.status.success());
    assert_eq!(
        String::from_utf8(linked.stdout).unwrap(),
        "Linked 6 packages: @thinpane/clipboard, @thinpane/file-system, @thinpane/notifications, \
         @thinpane/secure-store, @thinpane/sqlite, @thinpane/svg\n"
    );
    // Kept, so that the next time is faster.
    let target = outputs.join("template");
    run(Command::new("cargo")
        .current_dir(&app)
        .arg("build")
        .env("CARGO_TARGET_DIR", &target));

    let mut start = Command::new("npm");
    start
        .current_dir(&app)
        .arg("start")
        .env("CARGO_TARGET_DIR", &target);
    let mut window = App::launch(start, 800, 600, 1.0);
    window
        .wait_for(|picture| {
            let middle = picture.width() / 2;
            [BUTTON, SHAPE_COLOR]
                .iter()
                .all(|color| (0..picture.height()).any(|y| picture.pixel(middle, y) == *color))
        })
        .save(&outputs.join("template.png"));
    assert_eq!(window.id().as_deref(), Some("com.example.some-app"));
    assert!(window.close().success());

    let run_drive = |arguments: &[&str]| {
        let driven = Command::new("npx")
            .current_dir(&app)
            .args(["thinpane", "drive"])
            .args(arguments)
            .env("CARGO_TARGET_DIR", &target)
            .stderr(Stdio::inherit())
            .output()
            .unwrap();
        let printed = String::from_utf8(driven.stdout).unwrap();
        (driven.status.success(), printed)
    };
    let drive = |arguments: &[&str]| {
        let (is_done, printed) = run_drive(arguments);
        assert!(is_done, "{arguments:?} failed");
        printed
    };
    // Only `start` opens it.
    assert!(!run_drive(&["elements"]).0);
    let started = drive(&["start"]);
    assert!(started.contains("button \"Pressed 0 times\""), "{started}");
    // Cargo had nothing to choose itself.
    let lock = |thinpane: &Path| fs::read_to_string(thinpane.join("js/driver/Cargo.lock")).unwrap();
    assert_eq!(
        lock(&app.join("node_modules/thinpane")),
        lock(&packages.join("thinpane"))
    );
    drive(&["click \"Pressed 0 times\""]);
    // It follows edits, and keeps its state.
    let source = fs::read_to_string(app.join("App.tsx")).unwrap();
    let edited = source.replace("Hello from React Native", "Hello again");
    fs::write(app.join("App.tsx"), edited).unwrap();
    drive(&["wait \"Hello again\"", "wait \"Pressed 1 times\""]);
    drive(&["stop"]);

    // Each time with files of its own, unless they're to be kept.
    let place = |printed: &str| {
        let start = printed.find("file://").unwrap() + "file://".len();
        let path = printed[start..].split('"').next().unwrap();
        PathBuf::from(path)
    };
    let start_with = |options: &[&str]| {
        let printed = drive(&[&["start"], options].concat());
        drive(&["stop"]);
        place(&printed)
    };
    let [first, second] = [place(&started), start_with(&[])];
    assert_ne!(first, second);
    for path in [first, second] {
        assert!(path.starts_with(env::temp_dir()), "{}", path.display());
        assert!(!path.exists(), "{} is still there", path.display());
    }
    let data = app.join("some files/data/com.example.some-app");
    assert_eq!(start_with(&["--files", "some files"]), data);
    assert!(data.exists());
    // Cargo would fail with the second.
    let variable = format!("XDG_DATA_HOME={}", app.join("other").display());
    let other = start_with(&["--env", &variable, "--env", "CARGO_HOME=/dev/null"]);
    assert_eq!(other, app.join("other/com.example.some-app"));

    // Without Metro, it finds its bundle next to it.
    let programs = target.join("debug");
    run(Command::new("npx")
        .current_dir(&app)
        .args(["thinpane", "bundle"])
        .arg(programs.join("index.bundle")));
    let program = programs.join("some-app");
    let started = drive(&["start", "--", program.to_str().unwrap()]);
    assert!(started.contains("button \"Pressed 0 times\""), "{started}");
    drive(&["stop"]);

    // Without a package, its Rust part is gone too.
    let has_sqlite = || {
        let lock = fs::read_to_string(app.join("Cargo.lock")).unwrap();
        lock.contains("\"thinpane-sqlite\"")
    };
    assert!(has_sqlite());
    run(Command::new("npm")
        .current_dir(&app)
        .args(["uninstall", "@thinpane/sqlite"]));
    let source = fs::read_to_string(app.join("App.tsx")).unwrap();
    let kept: Vec<_> = source
        .lines()
        .filter(|line| !line.contains("SQLite"))
        .collect();
    fs::write(app.join("App.tsx"), kept.join("\n")).unwrap();
    let started = drive(&["start"]);
    assert!(started.contains("button \"Save\""), "{started}");
    assert!(!started.contains("button \"Open\""), "{started}");
    drive(&["stop"]);
    assert!(!has_sqlite());
    fs::remove_dir_all(&folder).unwrap();
}
