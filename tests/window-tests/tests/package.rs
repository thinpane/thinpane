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

    let licenses = target.join("package/AppDir/usr/bin/licenses.txt");
    let licenses = fs::read_to_string(licenses).unwrap();
    // From npm, Cargo, what the C++ is made of, Skia's library and Ubuntu.
    for name in [
        "react-native 0.",
        "winit-core 0.",
        "hermes",
        "libpng",
        "libicu74",
    ] {
        let is_there = licenses.lines().any(|line| line.contains(name));
        assert!(is_there, "nothing says what the license of {name} is");
    }
    assert!(!licenses.contains("<year>"));
}
