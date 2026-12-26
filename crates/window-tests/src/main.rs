//! Opens one of the apps the tests use, given its bundle and its name.

use std::{env, error::Error, path::Path};

use host::{App, Module};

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
        modules: &[greetings, server],
    })
}

/// A native module of its own.
fn greetings() -> Module {
    Module::new("Greetings")
        .function("hello", |name: String| Ok(format!("Hello, {name}")))
        .task("goodbye", |name: String| Ok(format!("Goodbye, {name}")))
}

/// Tells apps where the server of a test is.
fn server() -> Module {
    Module::new("Server").function("address", || Ok(env::var("SERVER").ok()))
}
