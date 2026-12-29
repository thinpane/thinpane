//! A counter with two buttons. `pnpm counter` bundles it and runs it.

use std::{env, error::Error, path::Path};

use host::{App, Background, TitleBar};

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
        background: Background {
            light: 0xf6f8fa,
            dark: 0xf6f8fa,
        },
        component: "Counter",
        bundle: Path::new(&bundle),
        fonts: &[],
        native: &[],
    })
}
