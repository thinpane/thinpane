//! Where a driven app keeps its files, apart from those of the user.

use std::{
    env,
    ffi::OsString,
    fs, io,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{self, Path, PathBuf},
    process::{self, Command},
};

use tempfile::TempDir;

/// The first argument of this program when Cargo runs an app through it.
pub const RUN_APP: &str = "run-app";

/// What the names of variables start with that are only for the app, until it runs.
const PREFIX: &str = "THINPANE_DRIVE_APP_";

/// What programs find their folders by, with the names of ours. The home folder stays, as
/// what an app starts may need the user's accounts and tools.
const FOLDERS: [(&str, &str); 4] = [
    ("XDG_DATA_HOME", "data"),
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_CACHE_HOME", "cache"),
    ("XDG_STATE_HOME", "state"),
];

pub enum Files {
    /// They start empty, and are removed with this.
    Temporary(TempDir),
    Kept(PathBuf),
}

impl Files {
    /// Without a folder, they're temporary.
    pub fn new(folder: Option<&Path>) -> io::Result<Self> {
        let files = match folder {
            // Programs ignore folders that aren't absolute.
            Some(folder) => Self::Kept(path::absolute(folder)?),
            None => Self::Temporary(
                tempfile::Builder::new()
                    .prefix("thinpane-drive-")
                    // As private as the usual ones.
                    .permissions(fs::Permissions::from_mode(0o700))
                    .tempdir()?,
            ),
        };
        for (_, name) in FOLDERS {
            fs::create_dir_all(files.path().join(name))?;
        }
        Ok(files)
    }

    fn path(&self) -> &Path {
        match self {
            Self::Temporary(folder) => folder.path(),
            Self::Kept(folder) => folder,
        }
    }

    /// What makes programs use them.
    pub fn variables(&self) -> impl Iterator<Item = (String, OsString)> {
        FOLDERS
            .map(|(variable, name)| (variable.to_owned(), self.path().join(name).into()))
            .into_iter()
    }
}

/// Sets variables only for the app that a command starts with `cargo run`. Cargo, Node and what
/// installs them have files of their own in the usual folders.
pub fn set_for_app_of(
    command: &mut Command,
    variables: impl Iterator<Item = (String, OsString)>,
    target: &str,
) {
    // Cargo splits this at spaces, which the program's real path may have.
    let program = format!("/proc/{}/exe {RUN_APP}", process::id());
    command
        .env(runner_variable(target), program)
        .envs(variables.map(|(name, value)| (format!("{PREFIX}{name}"), value)));
}

/// What Cargo runs programs for a target with.
fn runner_variable(target: &str) -> String {
    let target = target.to_uppercase().replace(['-', '.'], "_");
    format!("CARGO_TARGET_{target}_RUNNER")
}

/// Becomes the app that Cargo runs, with the variables that are for it. Only returns if it can't.
pub fn run_app(mut words: impl Iterator<Item = OsString>, target: &str) -> String {
    let Some(app) = words.next() else {
        return "it's run by Cargo, for `thinpane drive`".to_owned();
    };
    let mut command = Command::new(&app);
    command
        .args(words)
        // The app may use Cargo too.
        .env_remove(runner_variable(target));
    for (given, value) in env::vars_os() {
        if let Some(name) = given.to_str().and_then(|given| given.strip_prefix(PREFIX)) {
            command.env_remove(&given).env(name, value);
        }
    }
    format!("{} can't run: {}", app.display(), command.exec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variable(command: &Command, name: &str) -> Option<PathBuf> {
        let (_, value) = command.get_envs().find(|(other, _)| *other == name)?;
        value.map(PathBuf::from)
    }

    #[test]
    fn are_removed_unless_a_folder_is_given() {
        let files = Files::new(None).unwrap();
        let folder = files.path().to_owned();
        assert_ne!(Files::new(None).unwrap().path(), folder);
        fs::write(folder.join("data/note"), "").unwrap();
        drop(files);
        assert!(!folder.exists());

        let parent = TempDir::new().unwrap();
        let folder = parent.path().join("some/files");
        drop(Files::new(Some(&folder)).unwrap());
        fs::write(folder.join("data/note"), "").unwrap();
        drop(Files::new(Some(&folder)).unwrap());
        assert!(folder.join("data/note").exists());
    }

    #[test]
    fn are_only_for_the_app_when_cargo_runs_it() {
        let files = Files::new(None).unwrap();
        let mut command = Command::new("cargo");
        set_for_app_of(&mut command, files.variables(), "x86_64-unknown-linux-gnu");
        assert_eq!(variable(&command, "XDG_DATA_HOME"), None);
        let data = files.path().join("data");
        assert_eq!(
            variable(&command, "THINPANE_DRIVE_APP_XDG_DATA_HOME"),
            Some(data)
        );
        let runner = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER";
        assert!(variable(&command, runner).is_some());
    }
}
