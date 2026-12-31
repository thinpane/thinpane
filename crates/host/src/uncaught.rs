//! Tells what runs the app about errors that the app doesn't catch. They're printed too, but
//! between everything else.

use std::{env, fs::OpenOptions, io::Write};

/// The file to add them to, each with a zero at its end, if something wants to know.
const VARIABLE: &str = "THINPANE_ERRORS";

pub fn report(error: &str) {
    let Some(path) = env::var_os(VARIABLE) else {
        return;
    };
    let file = OpenOptions::new().append(true).open(path);
    // In one go, as it can be read at any time.
    let written = file.and_then(|mut file| file.write_all(format!("{error}\0").as_bytes()));
    if let Err(problem) = written {
        eprintln!("warning: failed to write to {VARIABLE}: {problem}");
    }
}
