//! Bundles the apps that tests run.

use std::{path::Path, process::Command};

/// Bundles an app, with its images next to the bundle. `entry` is relative to the
/// repository.
pub fn bundle(entry: &str, output: &Path) {
    let metro = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["js/cli.js", "bundle"])
        .arg(output)
        .arg(entry)
        .output()
        .expect("failed to run Metro");
    assert!(
        metro.status.success(),
        "Metro failed:\n{}{}",
        String::from_utf8_lossy(&metro.stdout),
        String::from_utf8_lossy(&metro.stderr),
    );
}
