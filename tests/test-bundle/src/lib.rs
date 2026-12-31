//! Bundles the apps that tests run.

use std::{path::Path, process::Command};

/// The `thinpane` command, to run with Node.
pub const CLI: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/thinpane/js/cli.js"
);

/// Bundles the app in a folder, with its images next to the bundle.
pub fn bundle(folder: &Path, entry: &str, output: &Path) {
    let metro = Command::new("node")
        .current_dir(folder)
        .args([CLI, "bundle"])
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
