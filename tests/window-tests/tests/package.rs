//! Packages the counter, and opens what that makes.
#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use thinpane_testing::{App, Role::Button};

#[test]
#[ignore = "takes minutes, as it compiles React Native again, and needs Podman or Docker"]
fn opens() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("counter");
    let status = Command::new("node")
        .current_dir(repository.join("examples/counter"))
        .arg(repository.join("packages/thinpane/js/cli.js"))
        .arg("package")
        .env("CARGO_TARGET_DIR", &target)
        .status()
        .unwrap();
    assert!(status.success());

    // Away from everything that it was made of.
    let folder = target.join("elsewhere");
    fs::create_dir_all(&folder).unwrap();
    let image = folder.join("Counter.AppImage");
    fs::copy(target.join("package/Counter-0.1.0-x86_64.AppImage"), &image).unwrap();
    let mut command = Command::new(image);
    // Containers can't mount it.
    command
        .current_dir(&folder)
        .env("APPIMAGE_EXTRACT_AND_RUN", "1");
    let mut app = App::launch_in_its_size(command);
    app.wait_for_element("Pressed 0 times 👋");
    app.click_on(Button.named("Add one"));
    app.wait_for_element("Pressed 1 time 👋");
    assert_eq!(app.id().as_deref(), Some("org.thinpane.counter"));
    assert!(app.close().success());
}
