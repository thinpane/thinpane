//! Measures how fast terminals are drawn, and how soon they answer keys. Run it with
//! `cargo bench --bench terminal`.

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

    use thinpane_testing::{App, Key, Picture};

    const KEYS: [Key; 4] = [Key::A, Key::B, Key::C, Key::D];

    pub fn main() {
        let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("terminal.bundle");
        test_bundle::bundle(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "benches/app/index.js",
            &bundle,
        );
        let open = |app: &str| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
            command.arg(&bundle).arg(app);
            // That's 200 by 50 with most fonts.
            let mut app = App::launch(command, 1600, 950, 1.0);
            app.wait_for(|picture| !picture.is_blank());
            app.run_for(Duration::from_millis(500));
            app
        };

        println!(
            "{:20}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}",
            "At 60 frames a second", "frames", "late", "CPU ms", "GPU ms", "MB", "GPU MB"
        );
        for app in [
            "TerminalText",
            "TerminalRainbow",
            "TerminalPicture",
            "TerminalNoise",
            "TerminalFlood",
            "TerminalsHidden",
        ] {
            let mut window = open(app);
            window.measure(Duration::from_secs(1), 60, |_| {});
            let measured = window.measure(Duration::from_secs(5), 60, |_| {});
            println!(
                "{app:20}{:>8}{:>8}{:>8.2}{:>8.2}{:>8}{:>8}",
                measured.frames,
                measured.late,
                measured.cpu_ms,
                measured.gpu_ms,
                measured.memory_mb,
                measured.gpu_memory_mb,
            );
        }

        let mut window = open("TerminalEcho");
        let active = window.measure_cpu(Duration::from_secs(4), 60, |_| {});
        // What it does when nothing happens for a while is done by then.
        window.run_for(Duration::from_secs(5));
        let idle = window.measure_cpu(Duration::from_secs(5), 60, |_| {});
        println!("Processor core used while idle: {active:.2}% at first, and {idle:.2}% later\n");

        println!(
            "{:20}{:>8}{:>8}",
            "From a key to a frame", "median", "worst"
        );
        for app in ["Input", "TerminalEcho", "TerminalFlood"] {
            let mut window = open(app);
            let mut times: Vec<_> = (0..60)
                .map(|index| {
                    let has_bar = app == "TerminalFlood";
                    let before = window.wait_for(|_| true);
                    let start = Instant::now();
                    window.press_key(&[], KEYS[index % KEYS.len()]);
                    window.wait_for(|picture| {
                        if has_bar {
                            picture.pixel(5, 5) != before.pixel(5, 5)
                        } else {
                            has_new_letter(&before, picture)
                        }
                    });
                    let time = start.elapsed();
                    window.run_for(Duration::from_millis(30));
                    time
                })
                .collect();
            times.sort();
            let to_ms = |time: Duration| time.as_secs_f64() * 1000.0;
            println!(
                "{app:20}{:>5.1} ms{:>5.1} ms",
                to_ms(times[times.len() / 2]),
                to_ms(times[times.len() - 1]),
            );
        }
    }

    /// Letters are only in the first line.
    fn has_new_letter(before: &Picture, now: &Picture) -> bool {
        (0..18).any(|y| (0..700).any(|x| before.pixel(x, y) != now.pixel(x, y)))
    }
}
