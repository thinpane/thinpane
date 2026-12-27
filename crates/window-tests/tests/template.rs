//! Makes an app from the template the way a user does, outside of this repository, and
//! opens it.
#![cfg(target_os = "linux")]

use std::{env, fs, path::Path, process::Command};

use test_compositor::App;

/// The color of `Button`.
const BUTTON: [u8; 3] = [0x1c, 0x71, 0xd8];

fn run(command: &mut Command) {
    let status = command.status().unwrap();
    assert!(status.success(), "{command:?} failed");
}

#[test]
#[ignore = "takes minutes, as it compiles React Native again"]
fn opens() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let outputs = Path::new(env!("CARGO_TARGET_TMPDIR"));
    // Inside the repository, it would find our packages.
    let folder = env::temp_dir().join("thinpane-template");
    let app = folder.join("some-app");
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir(&folder).unwrap();

    run(Command::new("npm")
        .current_dir(&repository)
        .args(["pack", "--pack-destination"])
        .arg(&folder));
    let package = folder.join("thinpane-0.0.0.tgz");
    run(Command::new("node")
        .arg(repository.join("create-thinpane/index.js"))
        .arg(&app)
        .arg("--no-install"));
    // It isn't published yet.
    run(Command::new("npm")
        .current_dir(&app)
        .arg("install")
        .arg(&package));
    run(Command::new("npx").current_dir(&app).arg("tsc"));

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
            (0..picture.height()).any(|y| picture.pixel(middle, y) == BUTTON)
        })
        .save(&outputs.join("template.png"));
    assert_eq!(window.id().as_deref(), Some("com.example.some-app"));
    assert!(window.close().success());
    fs::remove_dir_all(&folder).unwrap();
}
