//! Where the secrets are. Each belongs to an app, by its ID, and has a key.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as system;
#[cfg(not(target_os = "linux"))]
mod others;
#[cfg(not(target_os = "linux"))]
use others as system;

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
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    Cancelled,
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    Other,
}
