//! What the app says about errors that it doesn't catch.

use std::{
    fs::File,
    io::Read,
    os::fd::AsRawFd,
    process::{self, Command},
};

use rustix::fs::{MemfdFlags, memfd_create};

/// The variable that tells apps which file to add them to.
const VARIABLE: &str = "THINPANE_ERRORS";

pub struct Errors(File);

impl Errors {
    /// Has the app of a command tell about them.
    pub fn new(command: &mut Command) -> Self {
        // It's only in memory, so nothing is left of it.
        let file = memfd_create("errors", MemfdFlags::CLOEXEC).expect("failed to create a file");
        let path = format!("/proc/{}/fd/{}", process::id(), file.as_raw_fd());
        command.env(VARIABLE, path);
        Self(file.into())
    }

    /// Those since the last time.
    pub fn take(&mut self) -> Vec<String> {
        let mut errors = String::new();
        self.0
            .read_to_string(&mut errors)
            .expect("failed to read the app's errors");
        let errors = errors.split_terminator('\0');
        errors.map(|error| error.trim_end().to_owned()).collect()
    }
}
