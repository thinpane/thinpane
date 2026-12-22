//! Bundles the apps that tests run.

use std::{path::Path, process::Command};

/// Bundles an app with Metro. `entry` is relative to the repository.
pub fn bundle(entry: &str, output: &Path) {
    let metro = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["node_modules/metro/src/cli.js", "build", entry])
        .args(["--platform", "thinpane", "--config", "metro.config.js"])
        .arg("--out")
        .arg(output)
        .output()
        .expect("failed to run Metro");
    assert!(
        metro.status.success(),
        "Metro failed:\n{}{}",
        String::from_utf8_lossy(&metro.stdout),
        String::from_utf8_lossy(&metro.stderr),
    );
}
