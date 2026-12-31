//! What `thinpane drive` runs, with its options, `--` and the command that starts the app. The
//! script is its standard input.

use std::{
    env,
    io::{self, Read},
    panic,
    process::{Command, ExitCode},
    time::Duration,
};

use crate::drive::{Options, drive};

/// All that the program does.
pub fn drive_command() -> ExitCode {
    // It's told as an error instead.
    panic::set_hook(Box::new(|_| {}));
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("\n{}", problem.trim_end());
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut options = Options {
        size: None,
        timeout: Duration::from_secs(10),
    };
    let mut arguments = env::args().skip(1);
    loop {
        let name = arguments.next().ok_or("there's no command after --")?;
        if name == "--" {
            break;
        }
        let value = arguments.next().unwrap_or_default();
        match name.as_str() {
            "--size" => {
                let size = parse_size(&value).ok_or("--size is like 1100x720")?;
                options.size = Some(size);
            }
            "--timeout" => {
                let seconds = value.parse().ok().filter(|&seconds: &u64| seconds > 0);
                let seconds = seconds.ok_or("--timeout is a number of seconds")?;
                options.timeout = Duration::from_secs(seconds);
            }
            _ => return Err(format!("there's no option {name}")),
        }
    }
    let mut command = Command::new(arguments.next().ok_or("there's no command after --")?);
    command
        .args(arguments)
        // What the script prints is all that others may have to read.
        .stdout(io::stderr())
        // React Native's C++ warns each time an app starts and ends.
        .env("GLOG_minloglevel", "2");

    let mut script = String::new();
    io::stdin()
        .read_to_string(&mut script)
        .map_err(|error| format!("the script can't be read: {error}"))?;
    drive(command, &options, &script, &mut io::stdout())
}

fn parse_size(text: &str) -> Option<(i32, i32)> {
    let (width, height) = text.split_once('x')?;
    let size = (width.parse().ok()?, height.parse().ok()?);
    (size.0 > 0 && size.1 > 0).then_some(size)
}
