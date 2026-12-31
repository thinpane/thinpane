//! What `thinpane drive` runs. Its first arguments are the file to log to, and the program and
//! the script that are `thinpane` itself. The others are those of the user.

use std::{
    env,
    ffi::OsString,
    io::{self, IsTerminal, Read},
    mem,
    os::fd::{AsFd, OwnedFd},
    panic,
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
    time::Duration,
};

use rustix::process::setsid;

use crate::{
    drive::Options,
    files::{Files, HOME, RUN_APP, run_app, set_for_app_of},
    log::Shown,
    session::{Address, Request, keep_open},
};

/// How long an app stays open without scripts.
const IDLE_TIME: Duration = Duration::from_secs(30 * 60);

/// The first argument of the process that keeps the app open. Its standard input is where it's
/// asked for things.
const KEEP_OPEN: &str = "keep-open";

/// Comes after that if it has to remove the app's files, which are next.
const TEMPORARY: &str = "temporary";

#[derive(Debug, PartialEq)]
enum Action {
    Start,
    Stop,
    /// Does what these lines say, or else the standard input.
    Run(Vec<String>),
}

#[derive(Debug, PartialEq)]
struct Arguments {
    action: Action,
    size: Option<(i32, i32)>,
    timeout: Duration,
    /// Where the app keeps its files, if they stay when it closes.
    files: Option<PathBuf>,
    /// Variables for the app, but not for what builds it.
    env: Vec<(String, OsString)>,
    /// What starts the app, if it isn't `thinpane start`.
    command: Option<Vec<String>>,
}

impl Arguments {
    /// Whether they say how the app opens.
    fn changes_start(&self) -> bool {
        self.size.is_some()
            || self.files.is_some()
            || !self.env.is_empty()
            || self.command.is_some()
    }
}

/// All that the program does. The target is that of Cargo which it was built for, like the app.
pub fn drive_command(target: &str) -> ExitCode {
    // It's told as an error instead.
    panic::set_hook(Box::new(|_| {}));
    match run(target) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("\n{}", problem.trim_end());
            ExitCode::FAILURE
        }
    }
}

fn run(target: &str) -> Result<(), String> {
    let mut words = env::args_os().skip(1).peekable();
    if words.next_if(|first| first == RUN_APP).is_some() {
        return Err(run_app(words, target));
    }
    let mut given = env::args().skip(1).peekable();
    let kept = given.next_if(|first| first == KEEP_OPEN).map(|_| {
        let is_temporary = given.next().is_some_and(|kind| kind == TEMPORARY);
        Files::of(given.next().unwrap_or_default().into(), is_temporary)
    });
    let log = given.next().ok_or("it's run by `thinpane drive`")?;
    let thinpane: Vec<_> = given.by_ref().take(2).collect();
    let all: Vec<_> = given.collect();
    let arguments = parse(&all)?;
    let options = Options {
        size: arguments.size,
        timeout: arguments.timeout,
        log: log.into(),
    };
    let to_text = |error: io::Error| error.to_string();
    if let Some(files) = kept {
        // It goes on when the terminal closes.
        let _ = setsid();
        let listener = io::stdin().as_fd().try_clone_to_owned().map_err(to_text)?;
        let command = app_command(&arguments, &files, &thinpane, target);
        let last = keep_open(&listener.into(), command, &options, IDLE_TIME);
        // It closes with the process, once the files are gone.
        mem::forget(last.map_err(to_text)?);
        return Ok(());
    }

    let address = Address::of_current_folder().map_err(to_text)?;
    let ask = |request| {
        let answer = address.ask(&request, &mut io::stdout(), &mut io::stderr());
        answer.map_err(|error| format!("the open app can't be asked: {error}"))
    };
    match arguments.action {
        Action::Start => {
            let listener = match address.listen().map_err(to_text)? {
                Some(listener) => listener,
                None => {
                    ask(Request::Replace)?.transpose()?;
                    let listener = address.listen().map_err(to_text)?;
                    listener.ok_or("another app was opened meanwhile")?
                }
            };
            let files = Files::new(arguments.files.as_deref())
                .map_err(|error| format!("there's no place for the app's files: {error}"))?;
            let folder = files.folder().to_owned();
            eprintln!("The app logs to {}", Shown(&options.log));
            if arguments.env.iter().any(|(name, _)| name == HOME) {
                eprintln!("Its files are in {}\n", Shown(&folder));
            } else {
                eprintln!(
                    "Its files and its HOME are in {}\n\
                     With the user's accounts and tools instead: --env HOME=\"$HOME\"\n",
                    Shown(&folder)
                );
            }
            // Nobody else can ask before this one, who sees the app start.
            let mut keeper = Command::new(env::current_exe().map_err(to_text)?);
            keeper
                .arg(KEEP_OPEN)
                .arg(if files.is_temporary() {
                    TEMPORARY
                } else {
                    "kept"
                })
                .arg(&folder)
                .arg(&options.log)
                .args(&thinpane)
                .args(&all)
                .stdin(OwnedFd::from(listener))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(to_text)?;
            files.leave();
            ask(Request::Run {
                script: "elements".to_owned(),
                timeout: options.timeout,
            })?
            .ok_or("what keeps the app open can't start")??;
            eprintln!(
                "\nThe app stays open for `thinpane drive`, until `thinpane drive stop` or {} \
                 minutes without a script.",
                IDLE_TIME.as_secs() / 60
            );
            Ok(())
        }
        Action::Stop => {
            if ask(Request::Stop)?.transpose()?.is_none() {
                eprintln!("No app was open in this folder.");
            }
            Ok(())
        }
        Action::Run(lines) => {
            let script = if lines.is_empty() {
                read_script()?
            } else {
                lines.join("\n")
            };
            let request = Request::Run {
                script,
                timeout: options.timeout,
            };
            ask(request)?.ok_or("no app is open in this folder: `thinpane drive start` opens it")?
        }
    }
}

/// What starts the app.
fn app_command(arguments: &Arguments, files: &Files, thinpane: &[String], target: &str) -> Command {
    // The last of a name counts.
    let variables = files.variables().chain(arguments.env.iter().cloned());
    let mut command;
    if let Some([program, words @ ..]) = arguments.command.as_deref() {
        // It's the app itself.
        command = Command::new(program);
        command.args(words).envs(variables);
    } else {
        let [node, script] = thinpane else {
            unreachable!("`drive.js` passes both");
        };
        command = Command::new(node);
        command.args([script, "start"]);
        set_for_app_of(&mut command, variables, target);
    }
    // React Native's C++ warns each time an app starts and ends.
    command.env("GLOG_minloglevel", "2");
    // Its warnings are in the log, and would cover the app.
    command.env("THINPANE_TESTING", "1");
    command
}

fn read_script() -> Result<String, String> {
    const NOTHING: &str = "there's nothing to do: pass lines like elements or 'click \"Send\"', or \
                           a script as the standard input. See `thinpane drive --help`";
    // It would wait for the user to write one.
    if io::stdin().is_terminal() {
        return Err(NOTHING.to_owned());
    }
    let mut script = String::new();
    io::stdin()
        .read_to_string(&mut script)
        .map_err(|error| format!("the script can't be read: {error}"))?;
    if script.trim().is_empty() {
        return Err(NOTHING.to_owned());
    }
    Ok(script)
}

fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        action: Action::Run(Vec::new()),
        size: None,
        timeout: Duration::from_secs(10),
        files: None,
        env: Vec::new(),
        command: None,
    };
    let mut words = Vec::new();
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--" => {
                let command: Vec<_> = arguments.by_ref().cloned().collect();
                if command.is_empty() {
                    return Err("there's no command after --".to_owned());
                }
                parsed.command = Some(command);
            }
            "--size" => {
                let size = arguments.next().and_then(|size| parse_size(size));
                parsed.size = Some(size.ok_or("--size is like 1100x720")?);
            }
            "--files" => {
                let folder = arguments.next().filter(|folder| !folder.starts_with('-'));
                parsed.files = Some(folder.ok_or("--files is a folder")?.into());
            }
            "--env" => {
                let variable = arguments
                    .next()
                    .and_then(|variable| variable.split_once('='));
                let (name, value) = variable
                    .filter(|(name, _)| !name.is_empty())
                    .ok_or("--env is like NAME=value")?;
                parsed.env.push((name.to_owned(), value.into()));
            }
            "--timeout" => {
                let seconds = arguments.next().and_then(|seconds| seconds.parse().ok());
                let seconds = seconds.filter(|&seconds: &u64| (1..=86400).contains(&seconds));
                parsed.timeout =
                    Duration::from_secs(seconds.ok_or("--timeout is a number of seconds")?);
            }
            option if option.starts_with('-') => return Err(format!("there's no option {option}")),
            _ => words.push(argument.clone()),
        }
    }
    parsed.action = match words.first().map(String::as_str) {
        Some(action @ ("start" | "stop")) => {
            if words.len() > 1 {
                return Err(format!("{action} is on its own, without other commands"));
            }
            if action == "start" {
                Action::Start
            } else {
                Action::Stop
            }
        }
        // The shell takes the quotes, and splits what isn't in any.
        Some(command @ ("click" | "type" | "key" | "scroll" | "wait" | "gone" | "screenshot")) => {
            return Err(format!(
                "each line has to be in quotes, like 'click \"Send\"', but {command} is alone"
            ));
        }
        _ => Action::Run(words),
    };
    if parsed.action != Action::Start && parsed.changes_start() {
        return Err(
            "--size, --files, --env and a command after -- are only for `thinpane drive start`"
                .to_owned(),
        );
    }
    Ok(parsed)
}

fn parse_size(text: &str) -> Option<(i32, i32)> {
    let (width, height) = text.split_once('x')?;
    let size = (width.parse().ok()?, height.parse().ok()?);
    (size.0 > 0 && size.1 > 0).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(arguments: &[&str]) -> Result<Arguments, String> {
        let arguments: Vec<_> = arguments.iter().map(ToString::to_string).collect();
        parse(&arguments)
    }

    #[test]
    fn understands_arguments() {
        let given = [
            "start", "--size", "300x200", "--files", "me", "--env", "A=b=c", "--env", "D=", "--",
            "app", "--size", "--",
        ];
        let command = ["app", "--size", "--"].map(ToOwned::to_owned).to_vec();
        assert_eq!(
            parse_all(&given),
            Ok(Arguments {
                action: Action::Start,
                size: Some((300, 200)),
                timeout: Duration::from_secs(10),
                files: Some("me".into()),
                env: vec![("A".to_owned(), "b=c".into()), ("D".to_owned(), "".into())],
                command: Some(command),
            })
        );
        let lines = ["click \"Send\"", "elements"];
        let parsed = parse_all(&[lines[0], "--timeout", "3", lines[1]]).unwrap();
        assert_eq!(parsed.timeout, Duration::from_secs(3));
        let lines = lines.map(ToOwned::to_owned).to_vec();
        assert_eq!(parsed.action, Action::Run(lines));
        assert_eq!(parse_all(&["stop"]).unwrap().action, Action::Stop);
    }

    #[test]
    fn says_what_is_wrong() {
        for (arguments, problem) in [
            (&["--size", "9"][..], "--size is like"),
            (&["--timeout"], "--timeout is a number"),
            (&["--files", "--size"], "--files is a folder"),
            (&["--env", "HOME"], "--env is like"),
            (&["--env", "=a"], "--env is like"),
            (&["--loud"], "there's no option --loud"),
            (&["elements", "--files", "me"], "are only for"),
            (&["elements", "--"], "there's no command after --"),
            (&["click", "Send"], "each line has to be in quotes"),
            (&["start", "elements"], "start is on its own"),
            (
                &["stop", "--size", "9x9"],
                "are only for `thinpane drive start`",
            ),
            (
                &["stop", "--files", "me"],
                "are only for `thinpane drive start`",
            ),
        ] {
            let error = parse_all(arguments).unwrap_err();
            assert!(error.contains(problem), "{arguments:?}: {error}");
        }
    }
}
