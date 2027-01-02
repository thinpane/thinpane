//! Runs the user's shell. `@thinpane/terminal` shows the output of anything, so that's up to the
//! app.

use std::{
    env,
    io::{ErrorKind, Read, Write},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use thinpane::native::{Bytes, Error, Module, Native};

/// Ends with the app, and its programs hear of that.
struct Shell {
    master: Box<dyn MasterPty + Send>,
    input: mpsc::Sender<Bytes>,
    reader: Arc<Mutex<Box<dyn Read + Send>>>,
}

#[derive(Default)]
struct Shared {
    shell: Mutex<Option<Shell>>,
    started: Condvar,
}

pub fn native() -> Native {
    let shared = Arc::new(Shared::default());
    let module = Module::new("Shell")
        .function("resize", {
            let shared = Arc::clone(&shared);
            move |columns: u16, rows: u16| {
                let size = PtySize {
                    cols: columns,
                    rows,
                    ..PtySize::default()
                };
                let mut shell = shared.shell.lock().unwrap();
                if let Some(shell) = &*shell {
                    shell.master.resize(size)?;
                } else {
                    *shell = Some(start(size)?);
                    shared.started.notify_all();
                }
                Ok(())
            }
        })
        .function("write", {
            let shared = Arc::clone(&shared);
            move |data: Bytes| {
                if let Some(shell) = &*shared.shell.lock().unwrap() {
                    // That fails once the shell has ended.
                    let _ = shell.input.send(data);
                }
                Ok(())
            }
        })
        // Nothing once it has ended.
        .task("read", move || {
            let shell = shared.shell.lock().unwrap();
            let shell = shared.started.wait_while(shell, |shell| shell.is_none());
            let reader = shell
                .unwrap()
                .as_ref()
                .map(|shell| Arc::clone(&shell.reader));
            read(&mut **reader.unwrap().lock().unwrap())
        });
    Native {
        modules: vec![module],
        ..Native::default()
    }
}

fn start(size: PtySize) -> Result<Shell, Error> {
    let pair = native_pty_system().openpty(size)?;
    let mut command = CommandBuilder::new_default_prog();
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    if let Some(home) = env::home_dir() {
        command.cwd(home);
    }
    pair.slave.spawn_command(command)?;
    let mut writer = pair.master.take_writer()?;
    let (input, inputs) = mpsc::channel::<Bytes>();
    // A program that doesn't read would stop the app otherwise.
    thread::spawn(move || {
        for input in inputs {
            if writer.write_all(&input).is_err() {
                break;
            }
        }
    });
    Ok(Shell {
        input,
        reader: Arc::new(Mutex::new(pair.master.try_clone_reader()?)),
        master: pair.master,
    })
}

fn read(reader: &mut dyn Read) -> Result<Option<Bytes>, Error> {
    let mut output = vec![0; 64 * 1024];
    let length = match reader.read(&mut output) {
        Ok(length) => length,
        Err(error) if error.kind() == ErrorKind::Interrupted => return read(reader),
        // That's how Linux says that the shell has ended.
        Err(_) => 0,
    };
    output.truncate(length);
    Ok(Some(Bytes::from(output)).filter(|output| !output.is_empty()))
}
