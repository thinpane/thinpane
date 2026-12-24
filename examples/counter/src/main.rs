//! A counter with two buttons. `pnpm counter` bundles it and runs it.

use std::{env, error::Error, path::Path};

use host::App;

fn main() -> Result<(), Box<dyn Error>> {
    let bundle = env::args_os()
        .nth(1)
        .ok_or("pass the path of the app's bundle")?;
    host::run(&App {
        id: "org.thinpane.counter",
        title: "Counter",
        component: "Counter",
        bundle: Path::new(&bundle),
        fonts: &[],
    })
}
