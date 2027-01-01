// Without this, Windows opens a console next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::error::Error;

use thinpane::App;

fn main() -> Result<(), Box<dyn Error>> {
    thinpane::run(&App {
        // Change the `id` in it to a domain of yours before others use the app.
        details: include_str!("../app.json"),
        width: 800,
        height: 600,
        min_width: 320,
        min_height: 240,
        component: "App",
        native: &[thinpane_packages::native],
        ..App::default()
    })
}
