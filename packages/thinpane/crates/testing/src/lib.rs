//! A Wayland compositor for tests. It runs an app in an invisible window,
//! clicks in it and reads what it draws. What to click on is found like screen readers do,
//! by what it's called:
//!
//! ```no_run
//! # use std::process::Command;
//! use thinpane_testing::{App, Role::{Button, Field}};
//!
//! let mut app = App::launch(Command::new("target/debug/app"), 1100, 720, 1.0);
//! app.type_into(Field.named("Message"), "Hello");
//! app.click_on("Send");
//! app.wait_until_gone(Button.named("Stop"));
//! println!("{}", app.elements());
//! ```
//!
//! It only has what the tests need: one window that fills the screen, a mouse,
//! a keyboard and a clipboard. The app has to draw on the GPU.
#![cfg(target_os = "linux")]

pub mod bus;
mod compositor;
mod drive;
mod drive_command;
mod elements;
mod errors;
mod files;
mod find;
mod input_method;
mod key;
mod keyring;
mod log;
mod measure;
mod notifications;
mod picture;
mod screen_reader;
mod session;

use std::{
    env,
    io::{self, Read},
    mem,
    os::unix::process::CommandExt,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::net::UnixStream,
    },
    process::{Child, Command, ExitStatus},
    sync::{Arc, mpsc::channel},
    thread,
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
    process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open},
};
use smithay::{
    backend::input::{Axis, ButtonState, KeyState},
    reexports::wayland_server::Display,
    utils::{Logical, Size},
    wayland::selection::SelectionTarget,
};

use compositor::{Client, Compositor, MAIN_BUTTON, MIDDLE_BUTTON, RIGHT_BUTTON, TEXT, Window};
pub use drive::Options as DriveOptions;
pub use drive_command::drive_command;
pub use elements::{Area, Element, Elements, Query, Role, State};
use errors::Errors;
pub use input_method::Typing;
pub use key::Key;
pub use keyring::{Answer, Keyring};
pub use measure::Measurement;
use measure::Usage;
pub use notifications::Notification;
pub use picture::Picture;
use screen_reader::Desktop;
pub use screen_reader::{Act, By, ScreenReader};
pub use session::{Address, Request, keep_open};

/// How long the app has to do what a test waits for, unless that says otherwise. Metro alone needs a good part of it
/// when it has nothing in its cache.
const TIMEOUT: Duration = Duration::from_secs(60);

/// How long a key is held before it repeats.
const REPEAT_DELAY: Duration = Duration::from_secs(1);

/// Where text goes from one app to another.
#[derive(Debug, Clone, Copy)]
pub enum Board {
    /// What was copied.
    Clipboard,
    /// What's selected, which the middle mouse button pastes.
    Selection,
}

impl From<Board> for SelectionTarget {
    fn from(board: Board) -> Self {
        match board {
            Board::Clipboard => Self::Clipboard,
            Board::Selection => Self::Primary,
        }
    }
}

/// An app running in windows of its own. It's killed if it's still running
/// when this is dropped.
pub struct App {
    process: Child,
    /// Readable once the process has ended.
    process_fd: OwnedFd,
    display: Display<Compositor>,
    compositor: Compositor,
    /// Unless the test has a bus of its own.
    desktop: Option<Desktop>,
    errors: Errors,
    allows_errors: bool,
    /// Whether problems leave out most of what's in the windows, which can be asked for.
    is_brief: bool,
    /// How many made something fail.
    uncaught: usize,
    timeout: Duration,
    /// The one that runs.
    screen_reader: Option<ScreenReader>,
}

impl App {
    /// Starts an app whose window has the given size, on a screen with `scale`
    /// times as many pixels in each direction.
    ///
    /// The app only makes progress on screen while the test waits for it.
    pub fn launch(command: Command, width: i32, height: i32, scale: f64) -> Self {
        Self::launch_with(
            command,
            Some((width, height).into()),
            scale,
            true,
            Keyring::default(),
        )
    }

    /// Starts an app on a desktop with this keyring. Others get an empty one each.
    pub fn launch_with_keyring(
        command: Command,
        width: i32,
        height: i32,
        scale: f64,
        keyring: &Keyring,
    ) -> Self {
        let size = Some((width, height).into());
        Self::launch_with(command, size, scale, true, keyring.clone())
    }

    /// Starts an app that chooses the size of its window.
    pub fn launch_in_its_size(command: Command) -> Self {
        Self::launch_with(command, None, 1.0, true, Keyring::default())
    }

    /// Starts an app on a desktop that draws no title bars, like GNOME. Without a size, it
    /// chooses that of its window.
    pub fn launch_without_title_bars(
        command: Command,
        size: Option<(i32, i32)>,
        scale: f64,
    ) -> Self {
        Self::launch_with(
            command,
            size.map(Size::from),
            scale,
            false,
            Keyring::default(),
        )
    }

    fn launch_with(
        mut command: Command,
        size: Option<Size<i32, Logical>>,
        scale: f64,
        draws_title_bars: bool,
        keyring: Keyring,
    ) -> Self {
        let display = Display::new().expect("failed to create a Wayland display");
        let compositor = Compositor::new(&display.handle(), size, scale, draws_title_bars);

        // The app gets its end of the connection as its standard input, so that
        // no other app can connect. Without the other variables it can't open
        // its window on the real desktop either.
        let (ours, theirs) = UnixStream::pair().expect("failed to create a socket");
        display
            .handle()
            .insert_client(ours, Arc::new(Client::default()))
            .expect("failed to add the app to the display");
        // Neither can it follow the real desktop's settings, as it gets another bus.
        let has_bus = command.get_envs().any(|(name, _)| name == bus::VARIABLE);
        let desktop = (!has_bus).then(|| Desktop::new(&mut command, keyring));
        // The user's language doesn't matter either.
        const LANGUAGE: &str = "LANGUAGE";
        if !command.get_envs().any(|(name, _)| name == LANGUAGE) {
            command.env(LANGUAGE, "en_US");
        }
        let errors = Errors::new(&mut command);
        let process = command
            .stdin(OwnedFd::from(theirs))
            .env("WAYLAND_SOCKET", "0")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            // What the command starts can end with it, see `drop`.
            .process_group(0)
            .spawn()
            .unwrap_or_else(|error| panic!("failed to run {:?}: {error}", command.get_program()));
        let process_fd = pidfd_open(Pid::from_child(&process), PidfdFlags::empty())
            .expect("failed to watch the app");
        Self {
            process,
            process_fd,
            display,
            compositor,
            desktop,
            errors,
            allows_errors: false,
            is_brief: false,
            uncaught: 0,
            timeout: TIMEOUT,
            screen_reader: None,
        }
    }

    /// Changes how long the app has to do what's waited for. It's a minute at first.
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    /// Goes on when the app has an error that it doesn't catch, for tests of just that. Others
    /// fail then, as soon as they wait for something.
    pub fn allow_errors(&mut self) {
        self.allows_errors = true;
    }

    /// Waits until the window shows a picture that meets a condition.
    #[track_caller]
    pub fn wait_for(&mut self, condition: impl Fn(&Picture) -> bool) -> Picture {
        let deadline = Instant::now() + self.timeout;
        let mut checked = 0;
        loop {
            if let Some(window) = self.compositor.find_window()
                && window.frames != checked
            {
                checked = window.frames;
                if let Some(picture) = &window.picture
                    && condition(picture)
                {
                    return picture.clone();
                }
            }
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::Exited => panic!("the app ended: {}", self.process.wait().unwrap()),
                Progress::TimedOut => match self.picture() {
                    Some(picture) => {
                        let path = env::temp_dir().join("thinpane-timeout.png");
                        picture.save(&path);
                        panic!(
                            "the window never showed what the test waits for; it shows {}",
                            path.display()
                        );
                    }
                    None => panic!("the window never showed anything"),
                },
            }
        }
    }

    /// Measures an app on a screen that shows `rate` frames a second. Before each
    /// frame, `act` has to do something that changes it.
    #[track_caller]
    pub fn measure(
        &mut self,
        duration: Duration,
        rate: u32,
        act: impl FnMut(&mut Self),
    ) -> Measurement {
        self.compositor.copies_frames = false;
        let before = Usage::of(self.process.id());
        let first = self.frames();
        let late = self.play(duration, rate, act, |_| {});
        let after = Usage::of(self.process.id());
        let frames = self.frames() - first;
        self.compositor.copies_frames = true;
        Measurement::new(frames, late, &before, &after)
    }

    /// Measures how much of a processor core an app uses, in percent. `act` runs
    /// `rate` times a second.
    #[track_caller]
    pub fn measure_cpu(
        &mut self,
        duration: Duration,
        rate: u32,
        act: impl FnMut(&mut Self),
    ) -> f64 {
        let before = Usage::of(self.process.id());
        self.play(duration, rate, act, |_| {});
        let after = Usage::of(self.process.id());
        after.cpu_since(&before).as_secs_f64() / duration.as_secs_f64() * 100.0
    }

    /// Looks at each frame instead, which takes the GPU some time.
    #[track_caller]
    pub fn watch(
        &mut self,
        duration: Duration,
        rate: u32,
        act: impl FnMut(&mut Self),
        mut look: impl FnMut(&Picture),
    ) {
        self.play(duration, rate, act, |app| {
            if let Some(picture) = app.picture() {
                look(picture);
            }
        });
    }

    /// Returns how many frames were late.
    #[track_caller]
    fn play(
        &mut self,
        duration: Duration,
        rate: u32,
        mut act: impl FnMut(&mut Self),
        mut look: impl FnMut(&Self),
    ) -> u32 {
        self.compositor.is_paced = true;
        let end = Instant::now() + duration;
        let mut late = 0;
        let mut next = Instant::now();
        while next < end {
            let shown = self.frames();
            act(self);
            self.compositor.next_frame();
            next += Duration::from_secs(1) / rate;
            loop {
                match self.run(next) {
                    Progress::Ran => {}
                    Progress::TimedOut => break,
                    Progress::Exited => panic!("the app ended"),
                }
            }
            late += u32::from(self.frames() == shown);
            look(self);
        }
        self.compositor.is_paced = false;
        self.compositor.next_frame();
        late
    }

    /// Moves the mouse to a point in the window.
    pub fn move_mouse(&mut self, x: u32, y: u32) {
        self.compositor.move_mouse(x as i32, y as i32);
    }

    /// The same for one that may be outside the window, in its shadow.
    pub fn move_mouse_around(&mut self, x: i32, y: i32) {
        self.compositor.move_mouse(x, y);
    }

    /// Presses the main mouse button.
    pub fn press(&mut self) {
        self.compositor
            .mouse_button(MAIN_BUTTON, ButtonState::Pressed);
    }

    /// Releases the main mouse button.
    pub fn release(&mut self) {
        self.compositor
            .mouse_button(MAIN_BUTTON, ButtonState::Released);
    }

    /// Starts to drag something as another app, as each of these MIME types. That starts outside
    /// the window, so `move_mouse` brings it there, and `release` drops it.
    pub fn start_drag(&mut self, data: &[(&str, &[u8])]) {
        self.remove_mouse();
        self.press();
        self.compositor.start_drag(data);
    }

    /// Runs the app until what's dragged can be dropped where the mouse is, or can't.
    #[track_caller]
    pub fn wait_until_it_takes_drag(&mut self, takes_drag: bool) {
        let deadline = Instant::now() + self.timeout;
        while self.compositor.takes_drag != takes_drag {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::TimedOut => panic!("that it takes the drag is still {}", !takes_drag),
                Progress::Exited => panic!("the app ended"),
            }
        }
    }

    /// Runs the app until it's done with what was dropped on it, this many times.
    #[track_caller]
    pub fn wait_for_drops(&mut self, count: usize) {
        let deadline = Instant::now() + self.timeout;
        while self.compositor.finished_drops < count {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::TimedOut => panic!("the app didn't finish the drop"),
                Progress::Exited => panic!("the app ended"),
            }
        }
    }

    /// Moves the mouse to a point in the window and clicks the main button.
    pub fn click(&mut self, x: u32, y: u32) {
        self.move_mouse(x, y);
        self.press();
        self.release();
    }

    /// The same while a key is held.
    pub fn click_holding(&mut self, held: Key, x: u32, y: u32) {
        self.press_key_for(&[], held, |app| app.click(x, y));
    }

    /// Moves the mouse to a point in the window and clicks the right button.
    pub fn right_click(&mut self, x: u32, y: u32) {
        self.click_with(RIGHT_BUTTON, x, y);
    }

    /// Moves the mouse to a point in the window and clicks the middle button.
    pub fn middle_click(&mut self, x: u32, y: u32) {
        self.click_with(MIDDLE_BUTTON, x, y);
    }

    fn click_with(&mut self, button: u32, x: u32, y: u32) {
        self.move_mouse(x, y);
        self.compositor.mouse_button(button, ButtonState::Pressed);
        self.compositor.mouse_button(button, ButtonState::Released);
    }

    /// Copies or selects a text as another app.
    pub fn offer(&mut self, board: Board, text: &str) {
        self.compositor
            .offer(board.into(), Some(&[(TEXT, text.as_bytes())]));
    }

    /// Copies something else than plain text as another app, with its MIME type.
    pub fn offer_data(&mut self, kind: &str, data: &[u8]) {
        self.offer_all(&[(kind, data)]);
    }

    /// Copies something as several MIME types, from which the app can choose.
    pub fn offer_all(&mut self, data: &[(&str, &[u8])]) {
        self.compositor
            .offer(SelectionTarget::Clipboard, Some(data));
    }

    /// Copies a text as another app that hangs when it's asked for it.
    pub fn offer_nothing(&mut self, board: Board) {
        self.compositor.offer(board.into(), None);
    }

    /// Runs the app until it has copied or selected something since the last call, and
    /// returns that.
    #[track_caller]
    pub fn wait_for_offer(&mut self, board: Board) -> String {
        self.wait_until_offered(board.into());
        String::from_utf8(self.request(board.into(), TEXT)).expect("it isn't a text")
    }

    /// Runs the app until it has copied something since the last call, and returns it as each
    /// of these MIME types.
    #[track_caller]
    pub fn wait_for_data<const N: usize>(&mut self, kinds: [&str; N]) -> [Vec<u8>; N] {
        self.wait_until_offered(SelectionTarget::Clipboard);
        kinds.map(|kind| self.request(SelectionTarget::Clipboard, kind))
    }

    #[track_caller]
    fn wait_until_offered(&mut self, target: SelectionTarget) {
        let deadline = Instant::now() + self.timeout;
        while !self.compositor.offers.contains(&target) {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::TimedOut => panic!("the app offers nothing"),
                Progress::Exited => panic!("the app ended"),
            }
        }
        self.compositor.offers.retain(|offer| *offer != target);
    }

    #[track_caller]
    fn request(&mut self, target: SelectionTarget, kind: &str) -> Vec<u8> {
        let (mut data, to) = io::pipe().expect("failed to create a pipe");
        self.compositor.request(target, kind, to.into());
        self.display.flush_clients().expect("the app ended");
        let (sender, receiver) = channel();
        thread::spawn(move || {
            let mut read = Vec::new();
            let _ = sender.send(data.read_to_end(&mut read).map(|_| read));
        });
        receiver
            .recv_timeout(self.timeout)
            .expect("the app doesn't say what it offers")
            .expect("failed to read what the app offers")
    }

    /// Moves the mouse out of the window.
    pub fn remove_mouse(&mut self) {
        self.compositor.remove_mouse();
    }

    /// Runs the app until the mouse cursor has this name, or is hidden.
    #[track_caller]
    pub fn wait_for_cursor(&mut self, name: Option<&str>) {
        let deadline = Instant::now() + self.timeout;
        while self.compositor.cursor != name {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::TimedOut => {
                    panic!(
                        "the cursor is {:?} and not {name:?}",
                        self.compositor.cursor
                    )
                }
                Progress::Exited => panic!("the app ended"),
            }
        }
    }

    /// Presses a key and lets go of it, while others are held.
    pub fn press_key(&mut self, held: &[Key], key: Key) {
        self.press_key_for(held, key, |_| {});
    }

    /// The same, but it's held for long enough to repeat about ten times.
    pub fn hold_key(&mut self, held: &[Key], key: Key) {
        let duration = REPEAT_DELAY + Duration::from_millis(500);
        self.press_key_for(held, key, |app| app.play(duration, 60, |_| {}, |_| {}));
    }

    /// Does something while a key is held.
    pub fn press_key_for<T>(&mut self, held: &[Key], key: Key, wait: impl FnOnce(&mut Self) -> T) {
        for key in held {
            self.compositor.key(*key, KeyState::Pressed);
        }
        self.compositor.key(key, KeyState::Pressed);
        wait(self);
        self.compositor.key(key, KeyState::Released);
        for key in held {
            self.compositor.key(*key, KeyState::Released);
        }
    }

    /// Changes what the keys type, to a layout of XKB's.
    pub fn use_keyboard(&mut self, layout: &str, variant: &str) {
        self.compositor.use_keyboard(layout, variant);
    }

    /// Shows a text that the input method hasn't finished, with the cursor or what's
    /// selected in it. Like [`Self::commit`], it waits until something is typed into.
    #[track_caller]
    pub fn compose(&mut self, text: &str, cursor: (i32, i32)) {
        self.wait_for_input_method();
        self.compositor.input_method.compose(text, cursor);
    }

    /// Types a text that the input method finished, once the app has turned that on. It does
    /// when a field gets the keyboard, which can take a moment after a click.
    #[track_caller]
    pub fn commit(&mut self, text: &str) {
        self.wait_for_input_method();
        self.compositor.input_method.commit(text);
    }

    /// The app ignores what an input method types before it's turned on.
    #[track_caller]
    fn wait_for_input_method(&mut self) {
        let deadline = Instant::now() + self.timeout;
        while !self.compositor.input_method.typing.is_enabled {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::TimedOut => panic!("no field takes what the input method types"),
                Progress::Exited => panic!("the app ended"),
            }
        }
    }

    /// Runs the app until it tells the input method something that meets a condition.
    #[track_caller]
    pub fn wait_for_typing(&mut self, condition: impl Fn(&Typing) -> bool) -> Typing {
        let deadline = Instant::now() + self.timeout;
        loop {
            let typing = &self.compositor.input_method.typing;
            if condition(typing) {
                return typing.clone();
            }
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::TimedOut => {
                    panic!("it's {:?}", self.compositor.input_method.typing)
                }
                Progress::Exited => panic!("the app ended"),
            }
        }
    }

    /// Runs the app until something else that it does is noticed. Panics with a message if
    /// it never is.
    #[track_caller]
    pub fn run_until(&mut self, mut is_done: impl FnMut() -> bool, message: impl Fn() -> String) {
        let deadline = Instant::now() + self.timeout;
        while !is_done() {
            assert!(Instant::now() < deadline, "{}", message());
            // The app doesn't wake the test for what this waits for.
            let next = Instant::now() + Duration::from_millis(5);
            if let Progress::Exited = self.run(next) {
                panic!("the app ended");
            }
        }
    }

    /// Runs the app until it needs the locked keyring, and does what the user does then.
    #[track_caller]
    pub fn answer_keyring(&mut self, answer: Answer) {
        let keyring = self.desktop().keyring().clone();
        let mut asking = None;
        self.run_until(
            || {
                asking = keyring.take_question();
                asking.is_some()
            },
            || "the app never asked to unlock the keyring".to_owned(),
        );
        if let Some(app) = asking {
            self.desktop().answer_keyring(&app, answer);
        }
    }

    /// Runs the app until the user sees a notification with this title.
    #[track_caller]
    pub fn wait_for_notification(&mut self, title: &str) -> Notification {
        let notifications = self.desktop().notifications().clone();
        let mut found = None;
        self.run_until(
            || {
                let mut shown = notifications.shown().into_iter();
                found = shown.find(|notification| notification.title == title);
                found.is_some()
            },
            || {
                let shown = notifications.shown();
                format!("there's no notification {title:?}, only {shown:#?}")
            },
        );
        found.expect("it was found")
    }

    /// Those that the user sees now, with the oldest first.
    #[track_caller]
    pub fn notifications(&self) -> Vec<Notification> {
        self.desktop().notifications().shown()
    }

    /// Closes the notification with this title, like the user does.
    #[track_caller]
    pub fn dismiss_notification(&mut self, title: &str) {
        self.wait_for_notification(title);
        self.desktop().dismiss_notification(title);
    }

    /// Clicks on the notification with this title, which closes it. The app's window gets the
    /// keyboard if it asks for it then.
    #[track_caller]
    pub fn click_notification(&mut self, title: &str) {
        self.click_notification_on(title, None);
    }

    /// The same on one of its buttons.
    #[track_caller]
    pub fn click_notification_button(&mut self, title: &str, button: &str) {
        self.click_notification_on(title, Some(button));
    }

    #[track_caller]
    fn click_notification_on(&mut self, title: &str, button: Option<&str>) {
        self.wait_for_notification(title);
        let token = self.compositor.activation_token();
        self.desktop().click_notification(title, button, &token);
    }

    #[track_caller]
    fn desktop(&self) -> &Desktop {
        let desktop = self.desktop.as_ref();
        desktop.expect("the test has a bus of its own, without other programs")
    }

    /// Gives the window the keyboard, which it has at first, or takes it away.
    pub fn focus(&mut self, is_focused: bool) {
        self.compositor.focus_window(is_focused);
    }

    /// Whether the window has the keyboard.
    pub fn is_focused(&self) -> bool {
        self.compositor.focused_window() == Some(self.compositor.current)
    }

    /// Turns the mouse wheel down by a number of clicks.
    pub fn turn_wheel(&mut self, clicks: i32) {
        self.compositor.turn_wheel(Axis::Vertical, clicks);
    }

    /// Scrolls by a distance down and to the right, with two fingers on a
    /// touchpad.
    pub fn swipe(&mut self, x: f64, y: f64) {
        self.move_fingers(x, y);
        self.lift_fingers();
    }

    /// Part of a longer [`Self::swipe`].
    pub fn move_fingers(&mut self, x: f64, y: f64) {
        self.compositor.move_fingers(x, y);
    }

    /// Ends a swipe. It throws the content if the fingers were moving.
    pub fn lift_fingers(&mut self) {
        self.compositor.lift_fingers();
    }

    /// Puts a finger on the touchscreen, at a point in the window.
    pub fn put_finger(&mut self, finger: u32, x: u32, y: u32) {
        self.compositor.put_finger(finger, x, y);
    }

    pub fn move_finger(&mut self, finger: u32, x: u32, y: u32) {
        self.compositor.move_finger(finger, x, y);
    }

    pub fn lift_finger(&mut self, finger: u32) {
        self.compositor.lift_finger(finger);
    }

    /// Puts a finger on the touchscreen and lifts it.
    pub fn tap(&mut self, x: u32, y: u32) {
        self.put_finger(0, x, y);
        self.lift_finger(0);
    }

    /// Takes a moving finger from the app, as when the desktop has a gesture for it.
    pub fn cancel_finger(&mut self, finger: u32, x: u32, y: u32) {
        self.compositor.cancel_finger(finger, x, y);
    }

    /// How small the app says its window can be.
    pub fn min_size(&self) -> (i32, i32) {
        self.compositor.min_size().into()
    }

    /// Which app the window says it's of.
    pub fn id(&self) -> Option<String> {
        self.compositor.app_id()
    }

    /// How many windows the app has opened so far.
    pub fn opened_windows(&self) -> u32 {
        self.compositor.opened_windows
    }

    /// Everything else is about this window from now on, which is there or about to be. The
    /// first the app opened is 0, and it's that one at first.
    pub fn use_window(&mut self, number: u32) {
        self.compositor.current = number;
    }

    /// The same for the window that has the keyboard, if any does.
    pub fn use_focused_window(&mut self) {
        if let Some(number) = self.compositor.focused_window() {
            self.use_window(number);
        }
    }

    /// Hides the window behind others or shows it again. The app isn't told, but it can't
    /// draw more than one frame meanwhile.
    pub fn hide(&mut self, is_hidden: bool) {
        self.compositor.hide_window(is_hidden);
    }

    /// Waits until the app has closed the window.
    #[track_caller]
    pub fn wait_until_closed(&mut self) {
        let deadline = Instant::now() + self.timeout;
        while self.compositor.find_window().is_some() {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::Exited => panic!("the app ended"),
                Progress::TimedOut => panic!("the window is still open"),
            }
        }
    }

    fn picture(&self) -> Option<&Picture> {
        self.compositor.find_window()?.picture.as_ref()
    }

    fn frames(&self) -> u64 {
        self.compositor
            .find_window()
            .map_or(0, |window| window.frames)
    }

    fn title(&self) -> Option<String> {
        self.compositor.find_window()?.title()
    }

    /// Waits until the window has a title.
    #[track_caller]
    pub fn wait_for_title(&mut self, title: &str) {
        let deadline = Instant::now() + self.timeout;
        while self.title().as_deref() != Some(title) {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::Exited => panic!("the app ended"),
                Progress::TimedOut => panic!("the title is {:?}", self.title()),
            }
        }
    }

    /// Maximizes the window as the user would, or gives it its usual size again.
    pub fn maximize(&mut self, is_maximized: bool) {
        self.compositor.maximize_window(is_maximized);
    }

    /// Puts the window at the left half of the screen, which is 200 by 300.
    pub fn tile(&mut self) {
        self.compositor.tile_window();
    }

    /// What the window shows, together with the shadow around it.
    pub fn surroundings(&self) -> Option<&Picture> {
        self.compositor.find_window()?.surroundings.as_ref()
    }

    /// Moves the window to the other screen, which is 500 by 200 instead of 400 by 300, or
    /// back.
    pub fn change_screen(&mut self) {
        self.compositor.change_screen();
    }

    /// Waits until the app has minimized its window.
    #[track_caller]
    pub fn wait_until_minimized(&mut self) {
        self.wait_for_window(|window| window.is_minimized, "the window isn't minimized");
    }

    /// Runs the app until the window asks for the user's attention.
    #[track_caller]
    pub fn wait_for_attention(&mut self) {
        self.wait_for_window(
            |window| window.wants_attention,
            "the window never asked for attention",
        );
    }

    /// Runs the app until the window has asked this many times to move with the mouse.
    #[track_caller]
    pub fn wait_for_moves(&mut self, count: u32) {
        self.wait_for_window(|window| window.moves == count, "the window didn't move");
    }

    /// How many times the window has asked to move with the mouse.
    pub fn moves(&self) -> u32 {
        self.compositor
            .find_window()
            .map_or(0, |window| window.moves)
    }

    /// Runs the app until the window asks to resize with the mouse from an edge, like `Top` or
    /// `BottomLeft`. Before that, it must not have asked for another.
    #[track_caller]
    pub fn wait_for_resize(&mut self, edge: &str) {
        self.wait_for_window(
            |window| !window.resized.is_empty(),
            "the window isn't resized",
        );
        let resized = self.take_resized();
        assert_eq!(resized, [edge]);
    }

    /// The edges that the window has asked to resize from since the last time.
    pub fn take_resized(&mut self) -> Vec<String> {
        let window = self.compositor.find_window_mut();
        let edges = window.map(|window| mem::take(&mut window.resized));
        let edges = edges.unwrap_or_default();
        edges.iter().map(|edge| format!("{edge:?}")).collect()
    }

    /// Runs the app until it asks for the desktop's menu for the window, at a point in it.
    #[track_caller]
    pub fn wait_for_window_menu(&mut self, x: i32, y: i32) {
        self.wait_for_window(
            // The mouse is in the middle of a pixel, which may be rounded up.
            |window| {
                window
                    .menu
                    .is_some_and(|menu| [(x, y), (x + 1, y + 1)].contains(&menu))
            },
            "the window's menu isn't open there",
        );
    }

    /// Runs the app until the window wants a title bar of the desktop, or until it wants none.
    #[track_caller]
    pub fn wait_for_title_bar(&mut self, is_wanted: bool) {
        self.wait_for_window(
            |window| window.wants_title_bar == is_wanted,
            "the window's title bar is wrong",
        );
    }

    /// Waits until the windows stay the same for a moment, but not long if they never do.
    pub fn wait_until_still(&mut self) {
        const MOMENT: Duration = Duration::from_millis(100);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            let shown = self.compositor.progress();
            self.run_for(MOMENT);
            if self.compositor.progress() == shown {
                break;
            }
        }
    }

    /// Runs the app for a while.
    pub fn run_for(&mut self, duration: Duration) {
        let deadline = Instant::now() + duration;
        while matches!(self.run(deadline), Progress::Ran) {}
    }

    #[track_caller]
    fn wait_for_window(&mut self, condition: impl Fn(&Window) -> bool, problem: &str) {
        let deadline = Instant::now() + self.timeout;
        while !self.compositor.find_window().is_some_and(&condition) {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::Exited => panic!("the app ended"),
                Progress::TimedOut => panic!("{problem}"),
            }
        }
    }

    /// Presses the window's close button, which the app may not agree with.
    pub fn request_close(&self) {
        self.compositor.close_window();
    }

    /// Closes the window, as its close button would, and waits for the app to
    /// end.
    #[track_caller]
    pub fn close(self) -> ExitStatus {
        self.compositor.close_window();
        self.wait_until_ended()
    }

    /// Waits for the app to end by itself.
    #[track_caller]
    pub fn wait_until_ended(mut self) -> ExitStatus {
        let deadline = Instant::now() + self.timeout;
        loop {
            match self.run(deadline) {
                Progress::Ran => {}
                Progress::Exited => return self.process.wait().unwrap(),
                Progress::TimedOut => panic!("the app is still running"),
            }
        }
    }

    /// Closes the main window, if there still is one, and gives the app some time to end. Only
    /// an app that fails then is a problem.
    #[track_caller]
    pub(crate) fn finish(&mut self, time: Duration) {
        if let Some(number) = self.compositor.first_window() {
            self.use_window(number);
            self.compositor.close_window();
        }
        self.run_for(time);
        if let Some(status) = self.process.try_wait().unwrap() {
            assert!(status.success(), "the app ended: {status}");
        }
    }

    /// Sends the app what's new, then waits for it to do something and handles
    /// that.
    #[track_caller]
    fn run(&mut self, deadline: Instant) -> Progress {
        // It fails once the app has closed the connection, which the wait below
        // notices.
        let _ = self.display.flush_clients();
        if Instant::now() >= deadline {
            return Progress::TimedOut;
        }
        let [has_ended, _] =
            wait_for_any([self.process_fd.as_fd(), self.display.as_fd()], deadline);
        let errors = self.errors.take();
        if !errors.is_empty() && !self.allows_errors {
            self.uncaught += errors.len();
            panic!("the app doesn't catch an error:\n{}", errors.join("\n\n"));
        }
        if has_ended {
            return Progress::Exited;
        }
        self.dispatch();
        Progress::Ran
    }

    fn dispatch(&mut self) {
        self.display
            .dispatch_clients(&mut self.compositor)
            .expect("failed to handle the app's requests");
    }

    /// Keeps the app open until something else can be read, and returns false if that's never.
    /// The app isn't told to draw meanwhile, like behind other windows. Its errors are for
    /// [`Self::take_errors`].
    pub(crate) fn rest(&mut self, other: &impl AsFd, deadline: Instant) -> bool {
        self.compositor.is_paced = true;
        let is_readable = loop {
            let _ = self.display.flush_clients();
            let is_readable = if self.ended().is_some() {
                let [is_readable] = wait_for_any([other.as_fd()], deadline);
                is_readable
            } else {
                let app = [self.process_fd.as_fd(), self.display.as_fd()];
                let [is_readable, has_ended, has_requests] =
                    wait_for_any([other.as_fd(), app[0], app[1]], deadline);
                if has_requests && !has_ended {
                    self.dispatch();
                }
                is_readable
            };
            if is_readable {
                break true;
            }
            if Instant::now() >= deadline {
                break false;
            }
        };
        self.compositor.is_paced = false;
        self.compositor.next_frame();
        is_readable
    }

    /// Errors that the app didn't catch and that made nothing fail yet. They won't any more.
    pub(crate) fn take_errors(&mut self) -> Vec<String> {
        self.errors.take()
    }

    /// How the app ended, if it has.
    pub(crate) fn ended(&mut self) -> Option<ExitStatus> {
        self.process.try_wait().expect("it's our own process")
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Ok(None) = self.process.try_wait() {
            // The command may only be what starts the app, like `thinpane start`.
            let _ = kill_process_group(Pid::from_child(&self.process), Signal::KILL);
            let _ = self.process.wait();
        }
    }
}

/// Waits until something can be read from any of these, and returns from which.
fn wait_for_any<const N: usize>(fds: [BorrowedFd; N], deadline: Instant) -> [bool; N] {
    let left = deadline.saturating_duration_since(Instant::now());
    let left = Timespec::try_from(left).unwrap();
    let mut fds = fds.map(|fd| PollFd::from_borrowed_fd(fd, PollFlags::IN));
    match poll(&mut fds, Some(&left)) {
        Ok(_) | Err(Errno::INTR) => {}
        Err(error) => panic!("failed to wait for the app: {error}"),
    }
    fds.map(|fd| !fd.revents().is_empty())
}

enum Progress {
    Ran,
    Exited,
    TimedOut,
}
