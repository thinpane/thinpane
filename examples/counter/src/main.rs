//! A counter with two buttons. `pnpm counter` bundles it and runs it.

use std::{env, error::Error, path::Path};

use host::{App, TitleBar};

fn main() -> Result<(), Box<dyn Error>> {
    let bundle = env::args_os()
        .nth(1)
        .ok_or("pass the path of the app's bundle")?;
    host::run(&App {
        id: "org.thinpane.counter",
        title: "Counter",
        width: 480,
        height: 420,
        min_width: 320,
        min_height: 320,
        title_bar: TitleBar::System,
        component: "Counter",
        bundle: Path::new(&bundle),
        fonts: &[],
        native: &[],
    })
}
