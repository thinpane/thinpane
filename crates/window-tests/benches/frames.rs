//! Measures how fast a chat is drawn while it scrolls, in an invisible window.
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

    use test_compositor::App;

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

        let mut startups: Vec<_> = (0..7)
            .map(|_| {
                let start = Instant::now();
                open("Chat", (1000, 800));
                start.elapsed()
            })
            .collect();
        startups.sort();
        println!("Startup: {} ms", startups[3].as_millis());

        println!(
            "\n{:24}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}",
            "At 60 frames a second", "frames", "late", "CPU ms", "GPU ms", "MB", "GPU MB"
        );
        for size in [(1000, 800), (2560, 1440)] {
            for app in ["Chat", "FadedChat"] {
                let mut window = open(app, size);
                // The first frames fill caches.
                let scroll = |window: &mut App| window.swipe(0.0, 4.0);
                window.move_mouse(100, 100);
                window.measure(Duration::from_secs(1), 60, scroll);
                let measured = window.measure(Duration::from_secs(4), 60, scroll);
                println!(
                    "{:24}{:>8}{:>8}{:>8.2}{:>8.2}{:>8}{:>8}",
                    format!("{app} {}x{}", size.0, size.1),
                    measured.frames,
                    measured.late,
                    measured.cpu_ms,
                    measured.gpu_ms,
                    measured.memory_mb,
                    measured.gpu_memory_mb,
                );
            }
        }
    }
}
