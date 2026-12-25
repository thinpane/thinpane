use std::{
    env,
    fmt::Write as _,
    io::{self, IsTerminal},
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

use accesskit::ActionRequest;
use kurbo::Point;
use runtime::{
    ClipboardRequest, ColorScheme, Delegate, ImageRequest, JsError, LinkRequest, LogLevel,
    Preferences, StackFrame, WindowRequest,
};
use winit::event_loop::EventLoopProxy;

use crate::{
    development::Sources,
    links,
    shortcuts::{Shortcut, Shortcuts},
};

/// What other threads ask of the main one.
pub enum Wake {
    /// The app needs a frame.
    Frame,
    /// More of an image was downloaded.
    ImageProgress,
    Image(ImageRequest),
    /// The user may have changed something in the desktop's settings.
    Preferences(Preferences),
    /// How much larger than usual the user wants text.
    TextSize(f32),
    /// The app wants to look light or dark, or like the system again.
    ColorSchemeChosen(Option<ColorScheme>),
    Clipboard(ClipboardRequest),
    /// The text that was asked for to paste it.
    Paste(Place, String),
    /// An assistive tool wants to know what's in the window, or doesn't any more.
    Accessibility,
    /// It wants something done.
    Assist(ActionRequest),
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
    Window(WindowRequest),
    /// Metro made the script.
    Script(Vec<u8>),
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
    pub proxy: EventLoopProxy<Wake>,
    /// In development mode.
    pub sources: Option<Sources>,
    pub shortcuts: Arc<Mutex<Shortcuts>>,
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
        // This is how React Native marks errors from before the app starts.
        if self.sources.is_some()
            && error.is_fatal
            && let Some(message) = error.message.strip_prefix("[runtime not ready]: ")
        {
            let failure = without_colors(&format!("{message}\n\n{text}"));
            let _ = self.failure.set(failure);
            let _ = self.proxy.send_event(Wake::Failed);
        }
        eprint!("{}", for_terminal(text));
    }

    fn transaction_ready(&self) {
        // It fails only once the event loop is gone, when nothing is shown.
        let _ = self.proxy.send_event(Wake::Frame);
    }

    fn frame_requested(&self) {
        let _ = self.proxy.send_event(Wake::Frame);
    }

    fn image_requested(&self, request: ImageRequest) {
        let _ = self.proxy.send_event(Wake::Image(request));
    }

    fn color_scheme_chosen(&self, color_scheme: Option<ColorScheme>) {
        let _ = self.proxy.send_event(Wake::ColorSchemeChosen(color_scheme));
    }

    fn clipboard_requested(&self, request: ClipboardRequest) {
        let _ = self.proxy.send_event(Wake::Clipboard(request));
    }

    fn link_requested(&self, request: LinkRequest) {
        links::handle(request);
    }

    fn announcement_requested(&self, text: String, is_urgent: bool) {
        let _ = self
            .proxy
            .send_event(Wake::Announcement { text, is_urgent });
    }

    fn reload_requested(&self) {
        let _ = self.proxy.send_event(Wake::Reload);
    }

    fn errors_requested(&self) {
        let _ = self.proxy.send_event(Wake::Errors);
    }

    fn add_shortcut(&self, id: i32, keys: &str) -> Result<(), String> {
        let shortcut = Shortcut::parse(keys)
            .map_err(|reason| format!("`{keys}` isn't a shortcut: {reason}"))?;
        self.shortcuts.lock().unwrap().insert(id, shortcut);
        Ok(())
    }

    fn remove_shortcut(&self, id: i32) {
        self.shortcuts.lock().unwrap().remove(&id);
    }

    fn window_requested(&self, request: WindowRequest) {
        let _ = self.proxy.send_event(Wake::Window(request));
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
