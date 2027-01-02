//! Checks how apps get along with the desktop around them.

use std::{
    collections::HashMap,
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use thinpane_testing::{
    App, Board, Key, Picture,
    bus::{self, Address},
};
use tokio::runtime::Runtime;
use zbus::{Connection, Message, fdo, interface, zvariant::Value};

use crate::{BUNDLE, clipboard::has_length, command_on, open, open_scaled, output};

const RED: [u8; 3] = [255, 0, 0];
const YELLOW: [u8; 3] = [255, 255, 0];
const WHITE: [u8; 3] = [255, 255, 255];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// By the group they're in and their name.
type Setting = (&'static str, &'static str);

const COLOR_SCHEME: Setting = ("org.freedesktop.appearance", "color-scheme");
const CONTRAST: Setting = ("org.freedesktop.appearance", "contrast");
const ACCENT_COLOR: Setting = ("org.freedesktop.appearance", "accent-color");
const REDUCED_MOTION: Setting = ("org.freedesktop.appearance", "reduced-motion");
const MIDDLE_BUTTON_PASTES: Setting = ("org.gnome.desktop.interface", "gtk-enable-primary-paste");
const TEXT_SIZE: Setting = ("org.gnome.desktop.interface", "text-scaling-factor");

const WINDOW_BUTTONS: Setting = ("org.gnome.desktop.wm.preferences", "button-layout");

/// What the color scheme can be.
const DARK: u32 = 1;
const LIGHT: u32 = 2;

/// The program with the desktop's settings, and the name its messages come from.
const SETTINGS: (&str, &str) = ("org.freedesktop.portal.Desktop", ":1.1");

const SETTINGS_PATH: &str = "/org/freedesktop/portal/desktop";

/// Those that aren't here don't exist.
#[derive(Clone)]
struct Settings(Arc<Mutex<HashMap<Setting, Value<'static>>>>);

#[interface(name = "org.freedesktop.portal.Settings")]
impl Settings {
    fn read(&self, group: &str, name: &str) -> fdo::Result<Value<'static>> {
        // It's a variant in another.
        let value = self.read_one(group, name)?;
        Ok(Value::Value(Box::new(value)))
    }

    fn read_one(&self, group: &str, name: &str) -> fdo::Result<Value<'static>> {
        let settings = self.0.lock().unwrap();
        let mut settings = settings.iter();
        let setting = settings.find(|(setting, _)| **setting == (group, name));
        let (_, value) = setting.ok_or(fdo::Error::Failed("no such setting".to_owned()))?;
        Ok(value.try_clone().unwrap())
    }
}

/// A desktop that the app gets its settings from.
struct Desktop {
    settings: Settings,
    /// Different parts of the app follow different settings.
    connections: Arc<Mutex<Vec<Connection>>>,
    runtime: Runtime,
}

impl Desktop {
    /// Opens an app on a desktop with these settings.
    fn open<const N: usize>(name: &str, settings: [(Setting, Value<'static>); N]) -> (Self, App) {
        let (desktop, address) = Self::new(settings);
        (
            desktop,
            App::launch(command_on(&address, name), 200, 240, 1.0),
        )
    }

    /// Starts one without an app.
    fn new<const N: usize>(settings: [(Setting, Value<'static>); N]) -> (Self, Address) {
        let address = Address::new();
        let runtime = Runtime::new().unwrap();
        let listener = address.listen(&runtime);
        let desktop = Self {
            settings: Settings(Arc::new(Mutex::new(settings.into()))),
            connections: Arc::default(),
            runtime,
        };
        let settings = desktop.settings.clone();
        let connections = Arc::clone(&desktop.connections);
        desktop.runtime.spawn(async move {
            loop {
                let connection = bus::accept(&listener, &[SETTINGS], |builder| {
                    builder.serve_at(SETTINGS_PATH, settings.clone())
                })
                .await;
                connections.lock().unwrap().push(connection);
            }
        });
        (desktop, address)
    }

    fn change(&self, setting: Setting, value: impl Into<Value<'static>>) {
        let value = value.into();
        let (group, name) = setting;
        let interface = "org.freedesktop.portal.Settings";
        let message = Message::signal(SETTINGS_PATH, interface, "SettingChanged")
            .unwrap()
            .sender(SETTINGS.1)
            .unwrap()
            .build(&(group, name, &value))
            .unwrap();
        self.settings.0.lock().unwrap().insert(setting, value);
        for app in &*self.connections.lock().unwrap() {
            // Some parts only had one question.
            let _ = self.runtime.block_on(app.send(&message));
        }
    }
}

#[test]
fn follows_dark_mode() {
    let (desktop, mut app) = Desktop::open("ColorScheme", [(COLOR_SCHEME, DARK.into())]);
    // It never shows the wrong color first.
    let first = app.wait_for(|picture| [BLUE, RED].contains(&picture.pixel(50, 50)));
    assert_eq!(first.pixel(50, 50), BLUE);
    desktop.change(COLOR_SCHEME, LIGHT);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    desktop.change(COLOR_SCHEME, DARK);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
}

#[test]
fn has_a_background() {
    let (desktop, mut app) = Desktop::open("Background", [(COLOR_SCHEME, DARK.into())]);
    // It's there from the first frame, before the app is.
    let first = app.wait_for(|_| true);
    assert_eq!(first.pixel(50, 50), BLUE);
    desktop.change(COLOR_SCHEME, LIGHT);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    desktop.change(COLOR_SCHEME, DARK);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.wait_for(|picture| picture.pixel(10, 10) == GREEN);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
}

#[test]
fn follows_the_accent_color() {
    let settings = [(ACCENT_COLOR, Value::from((1.0, 1.0, 0.0)))];
    let (desktop, mut app) = Desktop::open("AccentColors", settings);
    // A box, a text, a border, a field, what's readable on them, and a fallback.
    const PLACES: [(u32, u32); 6] = [
        (50, 20),
        (120, 20),
        (100, 50),
        (20, 100),
        (50, 140),
        (50, 180),
    ];
    let shows = |picture: &Picture, accent, text| {
        let colors = PLACES.map(|(x, y)| picture.pixel(x, y));
        colors == [accent, accent, accent, accent, text, GREEN]
    };
    app.wait_for(|picture| shows(picture, YELLOW, [0; 3]));
    desktop.change(ACCENT_COLOR, (0.0, 0.0, 1.0));
    app.wait_for(|picture| shows(picture, BLUE, WHITE));
}

#[test]
fn follows_what_the_user_needs() {
    let settings = [(TEXT_SIZE, 1.5.into()), (REDUCED_MOTION, 1_u32.into())];
    let (desktop, mut app) = Desktop::open("UserNeeds", settings);
    let has_colors = |picture: &Picture, motion, contrast| {
        [picture.pixel(125, 25), picture.pixel(175, 25)] == [motion, contrast]
    };
    // How far down the blue goes behind the text and the field.
    let heights = |picture: &Picture| {
        [25, 75].map(|x| {
            let mut rows = 0..picture.height();
            rows.find(|y| picture.pixel(x, *y) != BLUE).unwrap_or(0)
        })
    };
    app.wait_for(|picture| has_colors(picture, GREEN, RED) && heights(picture) == [30, 30]);

    // What was typed gets larger as well.
    app.press_key(&[], Key::A);
    app.press_key(&[], Key::Enter);
    app.press_key(&[], Key::B);
    app.wait_for(|picture| heights(picture) == [30, 60]);
    desktop.change(TEXT_SIZE, 2.0);
    app.wait_for(|picture| heights(picture) == [40, 80]);
    desktop.change(TEXT_SIZE, 1.0);
    app.wait_for(|picture| heights(picture) == [20, 40]);

    desktop.change(REDUCED_MOTION, 0_u32);
    desktop.change(CONTRAST, 1_u32);
    app.wait_for(|picture| has_colors(picture, RED, GREEN));
}

#[test]
fn has_the_buttons_that_the_user_wants() {
    let (desktop, address) = Desktop::new([(WINDOW_BUTTONS, "appmenu:close".into())]);
    let command = command_on(&address, "Plain window");
    let mut app = App::launch_without_title_bars(command, Some((300, 132)), 1.0);
    // The first and the last places on both sides, and where there are none.
    let shows = |picture: &Picture, buttons: [bool; 4]| {
        let bar = picture.pixel(80, 24);
        buttons == [16, 44, 256, 284].map(|x| picture.pixel(x, 24) != bar)
    };
    // It never shows the wrong ones first.
    let first = app.wait_for(|picture| picture.pixel(100, 100) == RED);
    assert!(shows(&first, [false, false, false, true]));
    desktop.change(WINDOW_BUTTONS, "close,maximize:");
    app.wait_for(|picture| shows(picture, [true, true, false, false]));
    app.click(290, 16);
    app.click(44, 16);
    app.wait_for(|picture| picture.width() == 400 && picture.pixel(100, 100) == BLUE);
    app.click(0, 0);
    assert!(app.wait_until_ended().success());
}

/// The colors of the squares in an app's own title bar, from the left, where a window that's
/// 200 wide has them.
fn own_buttons(picture: &Picture) -> [[u8; 3]; 6] {
    [10, 30, 50, 150, 170, 190].map(|x| picture.pixel(x, 10))
}

#[test]
fn tells_apps_which_buttons_the_user_wants() {
    for (name, window) in [
        ("TitleBarButtons", 0),
        ("Other window with TitleBarButtons", 1),
    ] {
        let settings = [(WINDOW_BUTTONS, "appmenu:close".into())];
        let (desktop, address) = Desktop::new(settings);
        let mut app = App::launch(command_on(&address, name), 200, 100, 1.0);
        app.use_window(window);
        // It never shows the wrong ones first.
        let first = app.wait_for(|picture| picture.pixel(100, 10) == YELLOW);
        assert_eq!(
            own_buttons(&first),
            [YELLOW, YELLOW, YELLOW, YELLOW, YELLOW, RED]
        );
        desktop.change(WINDOW_BUTTONS, "close,maximize:minimize");
        app.wait_for(|picture| own_buttons(picture) == [RED, BLUE, YELLOW, YELLOW, YELLOW, GREEN]);
        desktop.change(WINDOW_BUTTONS, ":");
        app.wait_for(|picture| own_buttons(picture) == [YELLOW; 6]);
    }
}

#[test]
fn apps_have_all_buttons_if_the_desktop_does_not_say() {
    let mut app = open("TitleBarButtons", 200, 100);
    let first = app.wait_for(|picture| picture.pixel(100, 10) == YELLOW);
    assert_eq!(
        own_buttons(&first),
        [YELLOW, YELLOW, YELLOW, GREEN, BLUE, RED]
    );
}

#[test]
fn modals_only_move_if_the_user_wants() {
    let (desktop, mut app) = Desktop::open("SlidingModal", [(REDUCED_MOTION, 1_u32.into())]);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    // Whether it's ever seen on its way.
    let moves = |app: &mut App| {
        let mut moves = false;
        app.click(50, 50);
        app.watch(
            Duration::from_millis(600),
            60,
            |_| {},
            |picture| moves |= picture.pixel(50, 1) != picture.pixel(50, 238),
        );
        moves
    };
    assert!(!moves(&mut app));
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    desktop.change(REDUCED_MOTION, 0_u32);
    // The app hears of it a moment later, so the first may still not move.
    assert!((0..3).any(|_| moves(&mut app)));
}

#[test]
fn switches_only_slide_if_the_user_wants() {
    let (desktop, mut app) = Desktop::open("UsedSwitches", [(REDUCED_MOTION, 1_u32.into())]);
    app.wait_for(|picture| picture.pixel(22, 12) != WHITE);
    // The thumb is only ever in the middle on its way.
    let slides = |app: &mut App| {
        let mut slides = false;
        app.click(22, 12);
        app.watch(
            Duration::from_millis(400),
            60,
            |_| {},
            |picture| slides |= picture.pixel(22, 12) == WHITE,
        );
        slides
    };
    assert!(!slides(&mut app));
    app.wait_for(|picture| picture.pixel(32, 12) == WHITE && picture.pixel(12, 12) != WHITE);
    desktop.change(REDUCED_MOTION, 0_u32);
    // The app hears of it a moment later, so the first may still not slide.
    assert!((0..3).any(|_| slides(&mut app)));
}

/// GNOME turns it off with a setting.
#[test]
fn pastes_with_the_middle_button_if_the_desktop_does() {
    let (_desktop, mut app) = Desktop::open("CopiedFields", [(MIDDLE_BUTTON_PASTES, false.into())]);
    app.wait_for(has_length(7));
    app.offer(Board::Selection, "ab");
    app.offer(Board::Clipboard, "c");
    app.middle_click(95, 10);
    app.press_key(&[Key::Ctrl], Key::V);
    // Only the second one is pasted.
    app.wait_for(has_length(8));
}

#[test]
fn is_light_without_a_desktop() {
    open("ColorScheme", 100, 100).wait_for(|picture| picture.pixel(50, 50) == RED);
}

#[test]
fn knows_whether_it_has_the_keyboard() {
    let mut app = open("Focus", 100, 100);
    app.wait_for(|picture| [BLUE, GREEN].contains(&picture.pixel(50, 50)));
    app.focus(false);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.focus(true);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
}

#[test]
fn keeps_running_while_it_is_updated() {
    // Addresses write such names in another way.
    let folder = output("an app’s 100% folder");
    fs::create_dir_all(&folder).unwrap();
    let bundle = folder.join("index.bundle");
    fs::copy(&*BUNDLE, &bundle).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&bundle).arg("Focus");
    let mut app = App::launch(command, 100, 100, 1.0);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);

    // Like updates do, and `thinpane bundle`.
    let update = folder.join("update");
    fs::write(&update, "broken(").unwrap();
    fs::rename(&update, &bundle).unwrap();
    app.focus(false);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
}

#[test]
fn opens_links() {
    // The only programs the app finds. They stand in for the desktop's.
    let programs = output("programs");
    fs::create_dir_all(&programs).unwrap();
    let opened = output("opened");
    let _ = fs::remove_file(&opened);
    let write = |name: &str, script: &str| {
        let path = programs.join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    write(
        "xdg-open",
        &format!(
            r#"case "$1" in missing:*) exit 3;; esac; echo "$1" >> '{}'"#,
            opened.display()
        ),
    );
    write(
        "xdg-mime",
        r#"[ "$*" = "query default x-scheme-handler/mailto" ] && echo mail.desktop"#,
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&*BUNDLE).arg("Links");
    command.env("PATH", &programs);
    let mut app = App::launch(command, 300, 100, 1.0);
    app.wait_for(|picture| picture.pixel(50, 50) == BLUE);
    app.click(50, 50);
    app.wait_for(|picture| picture.pixel(50, 50) == GREEN);
    app.click(150, 50);
    app.wait_for(|picture| picture.pixel(150, 50) == RED);
    app.click(250, 50);
    app.wait_for(|picture| picture.pixel(250, 50) == GREEN);
    assert_eq!(
        fs::read_to_string(opened).unwrap(),
        "https://example.org/a%20b\n"
    );
}

#[test]
fn gives_the_window_a_title() {
    let mut app = open("Titles", 200, 100);
    app.wait_for_title("Titles");
    app.wait_for_title("Chats (0)");
    app.click(50, 75);
    app.wait_for_title("Chats (1)");
    // The dialog is newer, also than what changes behind it.
    app.click(150, 75);
    app.wait_for_title("Settings");
    app.click(50, 75);
    app.click(150, 75);
    app.wait_for_title("Titles");
}

#[test]
fn tells_apps_which_system_it_is() {
    open("KnowsSystem", 100, 100).wait_for_title("linux, The app's System, The app's Window");
}

#[test]
fn asks_before_closing() {
    let mut app = open("Unsaved", 200, 100);
    app.wait_for(|picture| picture.pixel(25, 50) == RED);
    app.click(25, 50);
    app.wait_for(|picture| picture.pixel(25, 50) == BLUE);
    for x in [75, 125] {
        app.request_close();
        app.wait_for(|picture| picture.pixel(x, 50) == BLUE);
    }
    // Nothing is left to save.
    app.click(25, 50);
    app.wait_for(|picture| picture.pixel(25, 50) == RED);
    assert!(app.close().success());

    let mut app = open("Unsaved", 200, 100);
    app.wait_for(|picture| picture.pixel(25, 50) == RED);
    app.click(25, 50);
    app.wait_for(|picture| picture.pixel(25, 50) == BLUE);
    app.click(175, 50);
    assert!(app.wait_until_ended().success());
}

#[test]
fn changes_how_the_window_is_shown() {
    let mut app = open("WindowButtons", 200, 100);
    // How wide it is, and the colors of the buttons for maximized and full screen.
    let shows = |app: &mut App, width, maximized, full_screen| {
        app.wait_for(|picture| {
            picture.width() == width
                && picture.pixel(25, 50) == maximized
                && picture.pixel(75, 50) == full_screen
        });
    };
    shows(&mut app, 200, RED, RED);
    app.click(25, 50);
    shows(&mut app, 400, BLUE, RED);
    // It's as large as before.
    app.click(75, 50);
    shows(&mut app, 400, BLUE, BLUE);
    app.click(75, 50);
    shows(&mut app, 400, BLUE, RED);
    app.click(25, 50);
    shows(&mut app, 200, RED, RED);
    app.click(75, 50);
    shows(&mut app, 400, RED, BLUE);
    app.click(75, 50);
    shows(&mut app, 200, RED, RED);

    // The user can do it too.
    app.maximize(true);
    shows(&mut app, 400, BLUE, RED);
    app.maximize(false);
    shows(&mut app, 200, RED, RED);

    app.click(125, 50);
    app.wait_until_minimized();
    app.click(175, 50);
    assert!(app.wait_until_ended().success());
}

#[test]
fn knows_the_size_of_the_screen() {
    for scale in [1.0, 1.5] {
        let mut app = open_scaled("ScreenSize", 100, 80, scale);
        let wait = |app: &mut App, width: u32, height: u32| {
            app.wait_for(|picture| {
                let pixel = |x, y| {
                    let physical = |position| (f64::from(position) * scale) as u32;
                    picture.pixel(physical(x), physical(y))
                };
                pixel(width - 2, height - 2) == BLUE
                    && pixel(width + 2, 2) == YELLOW
                    && pixel(2, height + 2) == YELLOW
                    && pixel(98, 78) == YELLOW
            });
        };
        wait(&mut app, 40, 30);
        // Wayland apps only find out with the next frame, or when they get the keyboard.
        app.change_screen();
        app.focus(false);
        app.focus(true);
        wait(&mut app, 50, 20);
    }
}

#[test]
fn closes_when_the_app_is_stuck() {
    let mut app = open("Stuck", 200, 100);
    // It's stopped with one.
    app.allow_errors();
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.click(50, 50);
    // Closing comes before presses that are as new.
    pause(&mut app, 200);
    app.request_close();
    pause(&mut app, 200);
    // The app had little time to answer.
    app.request_close();
    pause(&mut app, 2000);
    assert!(app.close().success());

    // It doesn't matter if it never wanted to be asked.
    let mut app = open("StuckForever", 200, 100);
    app.allow_errors();
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.click(50, 50);
    pause(&mut app, 200);
    let start = Instant::now();
    assert!(app.close().success());
    let duration = start.elapsed();
    assert!(duration < Duration::from_secs(10), "{duration:?}");
}

#[test]
fn finishes_after_closing() {
    let printed = output("finishes_after_closing.log");
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command
        .arg(&*BUNDLE)
        .arg("SavesWhenClosed")
        .stdout(fs::File::create(&printed).unwrap());
    let mut app = App::launch(command, 200, 100, 1.0);
    app.wait_for(|picture| picture.pixel(50, 50) == RED);
    app.request_close();
    // The user doesn't have to wait.
    app.wait_until_closed();
    let read = || fs::read_to_string(&printed).unwrap();
    assert!(!read().contains("saved"));
    assert!(app.wait_until_ended().success());
    assert!(read().ends_with("background\nsaved\n"), "{}", read());
}

#[test]
fn calls_the_modules_of_apps() {
    let mut app = open("CallsModule", 50, 50);
    app.wait_for(|picture| picture.pixel(25, 25) == BLUE);
    app.click(25, 25);
    app.wait_for(|picture| picture.pixel(25, 25) == GREEN);
}

/// Gives the app time, in milliseconds, in which it has to go on running.
#[track_caller]
fn pause(app: &mut App, duration: u64) {
    let end = Instant::now() + Duration::from_millis(duration);
    app.run_until(|| Instant::now() >= end, String::new);
}
