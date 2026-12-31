//! Tells apps which system they run on.

use std::env::{self, consts::OS};

use thinpane_native::Module;

/// Set by what uses the app instead of a person.
const TESTING: &str = "THINPANE_TESTING";

/// What `system` of the `thinpane` package and `Platform.isTesting` get it from. Rust has the
/// same names for systems.
pub fn module() -> Module {
    Module::new("ThinpaneSystem")
        .function("get", || Ok(OS))
        .function("isTesting", || Ok(env::var_os(TESTING).is_some()))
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
