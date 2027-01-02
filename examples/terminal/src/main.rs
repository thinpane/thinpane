//! A terminal with the user's shell.

mod shell;

use std::error::Error;

use thinpane::{App, Background};

fn main() -> Result<(), Box<dyn Error>> {
    thinpane::run(&App {
        details: include_str!("../app.json"),
        width: 800,
        height: 500,
        min_width: 240,
        min_height: 120,
        background: Background {
            light: 0xffffff,
            dark: 0x0d1117,
        },
        component: "Terminal",
        native: &[shell::native, thinpane_terminal::native],
        ..App::default()
    })
}
