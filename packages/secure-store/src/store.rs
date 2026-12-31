//! Where the secrets are. Each belongs to an app, by its ID, and has a key.

#[cfg(target_os = "linux")]
#[path = "store/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "store/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "store/windows.rs"]
mod system;

pub use system::{delete, get, is_available, set};

#[derive(Debug)]
pub struct Error {
    pub problem: Problem,
    pub message: String,
}

/// What apps can tell errors apart by.
#[derive(Debug, Clone, Copy)]
pub enum Problem {
    /// There's no keyring.
    Unavailable,
    /// The user didn't want to unlock it.
    #[cfg_attr(
        windows,
        expect(dead_code, reason = "it's unlocked while the user is there")
    )]
    Cancelled,
    Other,
}
