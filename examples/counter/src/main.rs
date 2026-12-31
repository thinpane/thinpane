//! A counter with two buttons.

use std::error::Error;

use thinpane::{App, Background};

fn main() -> Result<(), Box<dyn Error>> {
    thinpane::run(&App {
        id: "org.thinpane.counter",
        title: "Counter",
        width: 480,
        height: 420,
        min_width: 320,
        min_height: 320,
        background: Background {
            light: 0xf6f8fa,
            dark: 0xf6f8fa,
        },
        component: "Counter",
        ..App::default()
    })
}
