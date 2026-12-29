// Without this, Windows opens a console next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{env, error::Error};

use host::{App, Background, TitleBar};

fn main() -> Result<(), Box<dyn Error>> {
    // In development, the app comes from Metro instead.
    let bundle = env::current_exe()?.with_file_name("index.bundle");
    host::run(&App {
        // Change it to a domain of yours before others use the app.
        id: "com.example.my-app",
        title: "my-app",
        width: 800,
        height: 600,
        min_width: 320,
        min_height: 240,
        title_bar: TitleBar::System,
        // The same as in `App.tsx`, for the time until that's there.
        background: Background {
            light: 0xffffff,
            dark: 0xffffff,
        },
        component: "App",
        bundle: &bundle,
        fonts: &[],
        native: &[],
    })
}
