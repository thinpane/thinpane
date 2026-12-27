//! Opens one of the apps the tests use, given its bundle and its name.

use std::{env, error::Error, fs::File, io::Write, path::Path, thread, time::Duration};

use host::{App, Module, ModuleError};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let (Some(bundle), Some(app)) = (args.next(), args.next()) else {
        return Err("pass the path of the bundle and the name of the app".into());
    };
    host::run(&App {
        id: "org.thinpane.window-tests",
        title: &app,
        width: 800,
        height: 600,
        min_width: 0,
        min_height: 0,
        component: &app,
        bundle: Path::new(&bundle),
        fonts: &[Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/app/fonts/Cantarell-Bold.otf"
        ))],
        modules: &[greetings, notes, server],
    })
}

/// A native module of its own.
fn greetings() -> Module {
    Module::new("Greetings")
        .function("hello", |name: String| Ok(format!("Hello, {name}")))
        .task("goodbye", |name: String| Ok(format!("Goodbye, {name}")))
}

/// Saves in the file of a test.
fn notes() -> Module {
    Module::new("Notes")
        .task("save", |text: String| {
            let mut file = File::create(env::var("NOTES")?)?;
            let (start, end) = text.split_at(text.len() / 2);
            file.write_all(start.as_bytes())?;
            thread::sleep(Duration::from_millis(500));
            Ok(file.write_all(end.as_bytes())?)
        })
        .task("never", || -> Result<(), ModuleError> {
            loop {
                thread::park();
            }
        })
}

/// Tells apps where the server of a test is.
fn server() -> Module {
    Module::new("Server").function("address", || Ok(env::var("SERVER").ok()))
}
