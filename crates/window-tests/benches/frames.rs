//! Measures how fast a chat is drawn while it scrolls, in an invisible window,
//! and how well a list keeps up.
//! Run it with `cargo bench`.

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        path::Path,
        process::Command,
        time::{Duration, Instant},
    };

    use test_compositor::{App, Picture};

    pub fn main() {
        let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frames.js");
        test_bundle::bundle("crates/window-tests/benches/app/index.js", &bundle);
        let open = |app: &str, (width, height)| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
            command.arg(&bundle).arg(app);
            let mut app = App::launch(command, width, height, 1.0);
            app.wait_for(|picture| !picture.is_blank());
            app
        };

        for app in ["Chat", "List"] {
            let mut startups: Vec<_> = (0..7)
                .map(|_| {
                    let start = Instant::now();
                    open(app, (1000, 800));
                    start.elapsed()
                })
                .collect();
            startups.sort();
            println!("Startup of {app}: {} ms", startups[3].as_millis());
        }

        println!(
            "\n{:32}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}",
            "At 60 frames a second", "frames", "late", "CPU ms", "GPU ms", "MB", "GPU MB"
        );
        // How far each frame scrolls.
        const SLOW: f64 = 4.0;
        const FAST: f64 = 100.0;
        const FASTEST: f64 = 400.0;
        let small = (1000, 800);
        let large = (2560, 1440);
        for (app, size, speed) in [
            ("Chat", small, SLOW),
            ("FadedChat", small, SLOW),
            ("Chat", large, SLOW),
            ("FadedChat", large, SLOW),
            ("List", small, SLOW),
            ("List", small, FAST),
            ("List", small, FASTEST),
            ("Turning", small, 0.0),
        ] {
            let mut window = open(app, size);
            // The first frames fill caches.
            let scroll = |window: &mut App| window.swipe(0.0, speed);
            window.move_mouse(100, 100);
            window.measure(Duration::from_secs(1), 60, scroll);
            let measured = window.measure(Duration::from_secs(4), 60, scroll);
            println!(
                "{:32}{:>8}{:>8}{:>8.2}{:>8.2}{:>8}{:>8}",
                format!("{app} {}x{}, {speed} px", size.0, size.1),
                measured.frames,
                measured.late,
                measured.cpu_ms,
                measured.gpu_ms,
                measured.memory_mb,
                measured.gpu_memory_mb,
            );
        }

        // Down it waits for rows that haven't been measured, and up it has to
        // show again those that were removed.
        println!(
            "\n{:32}{:>8}{:>8}{:>8}",
            "How a list keeps up", "blank", "worst", "stopped"
        );
        for speed in [SLOW, FAST, FASTEST] {
            let mut window = open("List", small);
            window.move_mouse(100, 100);
            for (direction, speed) in [("down", speed), ("up", -speed)] {
                let mut blank = Vec::new();
                let mut stopped = 0;
                let mut last = None;
                window.watch(
                    Duration::from_secs(3),
                    60,
                    |window| window.swipe(0.0, speed),
                    |picture| {
                        blank.push(blank_part(picture));
                        stopped += u32::from(last.as_ref() == Some(picture));
                        last = Some(picture.clone());
                    },
                );
                let frames = blank.len() as f64;
                println!(
                    "{:32}{:>7.1}%{:>7.1}%{:>7.1}%",
                    format!("{} px {direction}", speed.abs()),
                    blank.iter().sum::<f64>() / frames * 100.0,
                    blank.iter().copied().fold(0.0, f64::max) * 100.0,
                    f64::from(stopped) / frames * 100.0,
                );
            }
        }
    }

    /// How much of the window is empty, other than the space between messages.
    fn blank_part(picture: &Picture) -> f64 {
        const SPACE: u32 = 40;
        let mut blank = 0;
        let mut run = 0;
        for y in 0..=picture.height() {
            if y < picture.height() && picture.is_blank_row(y) {
                run += 1;
            } else {
                blank += if run > SPACE { run } else { 0 };
                run = 0;
            }
        }
        f64::from(blank) / f64::from(picture.height())
    }
}
