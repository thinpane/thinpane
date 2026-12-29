//! Tells apps which system they run on.

use std::env::consts::OS;

use native::Module;

/// What `system` of the `thinpane` package gets it from. Rust has the same names for them.
pub fn module() -> Module {
    Module::new("System").function("get", || Ok(OS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_names_that_apps_know() {
        let expected = if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        };
        assert_eq!(OS, expected);
    }
}
