//! Measures how fast a chat is drawn while it scrolls, in an invisible window,
//! how well lists keep up, and how much memory photos take.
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

    use image::{Rgb, RgbImage};
    use thinpane_testing::{App, Picture};

    pub fn main() {
        let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frames.bundle");
        test_bundle::bundle(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "benches/app/index.js",
            &bundle,
        );
        save_photo(&bundle.with_file_name("photo.jpg"));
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

        let mut window = open("Chat", (1000, 800));
        window.move_mouse(100, 100);
        // Until the scrollbar is gone.
        window.measure_cpu(Duration::from_secs(2), 60, |_| {});
        let idle = window.measure_cpu(Duration::from_secs(2), 60, |_| {});
        let mut steps = 0;
        // As often as fast mice do.
        let moving = window.measure_cpu(Duration::from_secs(4), 1000, |window| {
            steps += 1;
            window.move_mouse(100 + steps % 700, 100 + steps % 500);
        });
        println!("Processor core used while idle: {idle:.1}%, and moving the mouse: {moving:.1}%");

        let mut window = open("IndicatorBelow", (1000, 800));
        window.measure_cpu(Duration::from_secs(1), 60, |_| {});
        let turning = window.measure_cpu(Duration::from_secs(4), 60, |_| {});
        println!("With an indicator that turns out of view: {turning:.1}%");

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
            ("BlurredChat", small, SLOW),
            ("Chat", large, SLOW),
            ("FadedChat", large, SLOW),
            ("BlurredChat", large, SLOW),
            ("List", small, SLOW),
            ("List", small, FAST),
            ("List", small, FASTEST),
            ("Photos", small, SLOW),
            ("Photos", small, FAST),
            ("Photos", small, FASTEST),
            ("Icons", small, SLOW),
            ("Turning", small, 0.0),
            ("Indicator", small, 0.0),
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
        // show again those that were removed. Photos also have to be decoded.
        println!(
            "\n{:32}{:>8}{:>8}{:>8}",
            "How lists keep up", "blank", "worst", "stopped"
        );
        for (app, speed) in ["List", "Photos"]
            .into_iter()
            .flat_map(|app| [SLOW, FAST, FASTEST].map(|speed| (app, speed)))
        {
            let mut window = open(app, small);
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
                    format!("{app}, {} px {direction}", speed.abs()),
                    blank.iter().sum::<f64>() / frames * 100.0,
                    blank.iter().copied().fold(0.0, f64::max) * 100.0,
                    f64::from(stopped) / frames * 100.0,
                );
            }
        }

        for speed in [FAST, FASTEST] {
            let mut waits: Vec<_> = (0..5)
                .map(|_| {
                    let mut window = open("Photos", small);
                    window.wait_for(|picture| blank_part(picture) == 0.0);
                    window.move_mouse(100, 100);
                    let scroll = |window: &mut App| window.swipe(0.0, speed);
                    window.watch(Duration::from_secs(1), 60, scroll, |_| {});
                    let start = Instant::now();
                    window.wait_for(|picture| blank_part(picture) == 0.0);
                    start.elapsed()
                })
                .collect();
            waits.sort();
            let wait = waits[2].as_millis();
            println!("Photos are there {wait} ms after scrolling {speed} px a frame");
        }

        let report = |moment: &str, window: &mut App| {
            let measured = window.measure(Duration::from_secs(1), 60, |_| {});
            println!(
                "{moment:32}{:>8}{:>8}",
                measured.memory_mb, measured.gpu_memory_mb
            );
        };
        println!("\n{:32}{:>8}{:>8}", "Memory of photos", "MB", "GPU MB");
        let mut window = open("PhotosOnPress", small);
        report("Before", &mut window);
        for _ in 0..3 {
            window.click(100, 100);
            window.measure(Duration::from_secs(4), 60, |window| {
                window.swipe(0.0, FAST);
            });
            report("Scrolled", &mut window);
            window.click(100, 100);
            report("Removed", &mut window);
        }

        println!("\n{:32}{:>8}{:>8}", "Memory of windows", "MB", "GPU MB");
        let mut window = open("Windows", small);
        report("Without others", &mut window);
        let mut opened = 0;
        for _ in 0..2 {
            for count in 1..=3 {
                window.click(100, 100);
                opened += 1;
                window.use_window(opened);
                window.wait_for(|picture| !picture.is_blank());
                window.use_window(0);
                report(&format!("With {count} others"), &mut window);
            }
            window.click(900, 100);
            window.use_window(opened);
            window.wait_until_closed();
            window.use_window(0);
            report("Closed", &mut window);
        }
    }

    /// Saves one as large as a phone takes, with 12 megapixels and some noise.
    fn save_photo(path: &Path) {
        let mut noise = 1_u32;
        let photo = RgbImage::from_fn(4000, 3000, |x, y| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let wave = |length: f32, start: f32| {
                let wave = (x as f32 / length + start).sin() * (y as f32 / length).cos();
                (128.0 + wave * 100.0) as u8 + (noise % 24) as u8
            };
            Rgb([wave(300.0, 0.0), wave(170.0, 1.0), wave(90.0, 2.0)])
        });
        photo.save(path).unwrap();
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
