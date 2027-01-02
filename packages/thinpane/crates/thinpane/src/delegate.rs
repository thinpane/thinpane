use std::{
    env,
    fmt::Write as _,
    io::{self, IsTerminal},
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
};

use accesskit::ActionRequest;
use bytes::Bytes;
use kurbo::Point;
use thinpane_runtime::{
    ClipboardRequest, ColorScheme, Delegate, DragEvent, ImageRequest, JsError, LinkRequest,
    LogLevel, Paste, Preferences, ShortcutOptions, StackFrame, WindowRequest,
};
use winit::event_loop::EventLoopProxy;

use crate::{
    clipboard::{self, Board},
    development::Sources,
    links,
    shortcuts::{Shortcut, Shortcuts},
    uncaught,
    window_buttons::Buttons,
};

/// What other threads ask of the main one. Windows are known by the tags of their root views.
pub enum Wake {
    /// JavaScript or an animation needs a frame, whatever window it's of.
    Frame,
    /// Something changed in this window.
    Changed(i32),
    /// Something looks different in this window.
    Redraw(i32),
    /// More of an image was downloaded.
    ImageProgress,
    ImageDone,
    Image(ImageRequest),
    /// The user may have changed something in the desktop's settings.
    Preferences(Preferences),
    /// How much larger than usual the user wants text.
    TextSize(f32),
    /// Which buttons title bars have changed.
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    WindowButtons(Buttons),
    /// The app wants to look light or dark, or like the system again.
    ColorSchemeChosen(Option<ColorScheme>),
    Clipboard(clipboard::Request),
    /// What a window asked for to paste it.
    Paste(i32, Place, Paste),
    /// What was dropped on a view can be told now.
    Dropped(DragEvent),
    /// An assistive tool wants to know what's in a window, or doesn't any more.
    Accessibility(i32),
    /// It wants something done.
    Assist(i32, ActionRequest),
    /// Screen readers should say something, and at once if it's urgent.
    Announcement {
        text: String,
        is_urgent: bool,
    },
    /// The app should start again, with what its script is now.
    Reload,
    /// One of its files changed.
    Edited,
    /// There's an error to show in the window.
    Errors,
    /// The app's script failed before the app could start, in development mode.
    Failed,
    /// JavaScript stopped at a breakpoint, or goes on.
    Paused(bool),
    /// Metro couldn't make the script, and says why.
    NoScript(String),
    /// The app has nothing left to do, and can end.
    Finished,
    /// The user wants to close this window, with the close button that we draw.
    CloseRequested(i32),
    /// The app wants something of its windows.
    Windows,
    /// Metro made the script.
    Script(Bytes),
}

/// Asks things of the main thread, from any other.
#[derive(Clone)]
pub struct Proxy {
    wakes: Sender<Wake>,
    event_loop: EventLoopProxy,
}

impl Proxy {
    /// Also returns where what's asked comes, whenever the event loop says that it woke up.
    pub fn new(event_loop: EventLoopProxy) -> (Self, Receiver<Wake>) {
        let (wakes, received) = channel();
        (Self { wakes, event_loop }, received)
    }

    pub fn send(&self, wake: Wake) {
        // It fails only once the event loop is gone, when nothing is shown.
        let _ = self.wakes.send(wake);
        self.event_loop.wake_up();
    }
}

/// Where to paste.
#[derive(Debug, Clone, Copy)]
pub enum Place {
    /// In the `TextInput` with this tag.
    Field(i32),
    /// Where the mouse was.
    Point(Point),
}

pub struct HostDelegate {
    pub proxy: Proxy,
    /// In development mode.
    pub sources: Option<Sources>,
    pub shortcuts: Arc<Mutex<Shortcuts>>,
    /// Where the app says what it wants of its windows, with the tags of their root views.
    pub window_requests: Sender<(i32, WindowRequest)>,
    /// Why the script failed, once it has.
    pub failure: Arc<OnceLock<String>>,
}

impl Delegate for HostDelegate {
    fn log(&self, level: LogLevel, message: String) {
        // What comes after that only misleads, like that there's no app.
        if self.failure.get().is_some() {
            return;
        }
        let message = match &self.sources {
            Some(sources) => for_terminal(sources.find_in(message)),
            None => message,
        };
        match level {
            LogLevel::Trace | LogLevel::Info => println!("{message}"),
            LogLevel::Warning => eprintln!("warning: {message}"),
            LogLevel::Error => eprintln!("error: {message}"),
        }
    }

    fn error(&self, error: JsError) {
        if self.failure.get().is_some() {
            return;
        }
        // React Native has logged the message already.
        let mut text = String::new();
        let stack = match &self.sources {
            Some(sources) => {
                // This is how React Native passes on what Metro says is wrong with a
                // file. The message has the place already.
                if error
                    .stack
                    .first()
                    .is_some_and(|frame| frame.function == "showCompileError")
                {
                    uncaught::report(&without_colors(&error.message));
                    return;
                }
                // Metro doesn't know until that's fixed. Places in the script would say
                // nothing.
                let origin = sources.find(&error.stack).unwrap_or_default();
                if let Some(code) = origin.code {
                    let _ = writeln!(text, "{code}");
                }
                origin.stack
            }
            None => error.stack,
        };
        for frame in &stack {
            let _ = writeln!(text, "    at {}", describe(frame));
        }
        // This is how it marks those of promises, which come a moment later.
        let is_in_promise = error.message.starts_with("Error: Uncaught (in promise");
        if error.is_fatal || is_in_promise {
            let message = match &self.sources {
                Some(sources) => sources.find_in(error.message.clone()),
                None => error.message.clone(),
            };
            uncaught::report(&without_colors(&format!("{message}\n{text}")));
        }
        // This is how React Native marks errors from before the app starts.
        if self.sources.is_some()
            && error.is_fatal
            && let Some(message) = error.message.strip_prefix("[runtime not ready]: ")
        {
            let failure = without_colors(&format!("{message}\n\n{text}"));
            let _ = self.failure.set(failure);
            self.proxy.send(Wake::Failed);
        }
        eprint!("{}", for_terminal(text));
    }

    fn transaction_ready(&self, window: i32) {
        self.proxy.send(Wake::Changed(window));
    }

    fn frame_requested(&self) {
        self.proxy.send(Wake::Frame);
    }

    fn finished(&self) {
        self.proxy.send(Wake::Finished);
    }

    fn image_requested(&self, request: ImageRequest) {
        self.proxy.send(Wake::Image(request));
    }

    fn color_scheme_chosen(&self, color_scheme: Option<ColorScheme>) {
        self.proxy.send(Wake::ColorSchemeChosen(color_scheme));
    }

    fn clipboard_requested(&self, request: ClipboardRequest) {
        self.proxy.send(Wake::Clipboard(match request {
            ClipboardRequest::Write(text) => clipboard::Request::copy(Board::Clipboard, text),
            ClipboardRequest::Share(text) => clipboard::Request::copy(Board::Selection, text),
            ClipboardRequest::Read(promise) => {
                clipboard::Request::paste(Board::Clipboard, move |text| promise.resolve(&text))
            }
        }));
    }

    fn link_requested(&self, request: LinkRequest) {
        links::handle(request);
    }

    fn announcement_requested(&self, text: String, is_urgent: bool) {
        self.proxy.send(Wake::Announcement { text, is_urgent });
    }

    fn reload_requested(&self) {
        self.proxy.send(Wake::Reload);
    }

    fn errors_requested(&self) {
        self.proxy.send(Wake::Errors);
    }

    fn add_shortcut(
        &self,
        window: i32,
        id: i32,
        keys: &str,
        options: ShortcutOptions,
    ) -> Result<(), String> {
        let mut shortcut = Shortcut::parse(keys)
            .map_err(|reason| format!("`{keys}` isn't a shortcut: {reason}"))?;
        shortcut.options = options;
        let mut shortcuts = self.shortcuts.lock().unwrap();
        shortcuts.insert((window, id), shortcut);
        Ok(())
    }

    fn remove_shortcut(&self, window: i32, id: i32) {
        self.shortcuts.lock().unwrap().remove(&(window, id));
    }

    fn window_requested(&self, window: i32, request: WindowRequest) {
        let _ = self.window_requests.send((window, request));
        self.proxy.send(Wake::Windows);
    }
}

/// Says where a function is, in a way that terminals make links of.
pub fn describe(frame: &StackFrame) -> String {
    if frame.file.is_empty() {
        return frame.function.clone();
    }
    let folder = env::current_dir().unwrap_or_default();
    let file = Path::new(&frame.file);
    let file = file.strip_prefix(folder).unwrap_or(file).display();
    // Hermes counts columns from 0, and editors from 1.
    let column = frame.column + 1;
    format!("{} ({file}:{}:{column})", frame.function, frame.line)
}

/// Removes the codes for colors, which Metro always uses, if errors aren't printed in a
/// terminal.
pub fn for_terminal(text: String) -> String {
    if io::stderr().is_terminal() {
        text
    } else {
        without_colors(&text)
    }
}

pub fn without_colors(text: &str) -> String {
    let mut parts = text.split("\x1b[");
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        plain.push_str(part.split_once('m').map_or("", |(_, rest)| rest));
    }
    plain
}
