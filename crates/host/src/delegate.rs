use std::{
    env,
    fmt::Write as _,
    io::{self, IsTerminal},
    path::Path,
};

use runtime::{ColorScheme, Delegate, ImageRequest, JsError, LinkRequest, LogLevel, StackFrame};
use winit::event_loop::EventLoopProxy;

use crate::{development::Sources, links};

/// What other threads ask of the main one.
pub enum Wake {
    /// The app needs a frame.
    Frame,
    /// More of an image was downloaded.
    ImageProgress,
    Image(ImageRequest),
    /// The system may have changed between light and dark mode.
    ColorScheme(ColorScheme),
    /// The app wants to look light or dark, or like the system again.
    ColorSchemeChosen(Option<ColorScheme>),
    /// The app should start again, with what its script is now.
    Reload,
    /// Metro made the script.
    Script(Vec<u8>),
}

pub struct HostDelegate {
    pub proxy: EventLoopProxy<Wake>,
    /// In development mode.
    pub sources: Option<Sources>,
}

impl Delegate for HostDelegate {
    fn log(&self, level: LogLevel, message: String) {
        let message = match &self.sources {
            Some(sources) => sources.find_in(message),
            None => message,
        };
        match level {
            LogLevel::Trace | LogLevel::Info => println!("{message}"),
            LogLevel::Warning => eprintln!("warning: {message}"),
            LogLevel::Error => eprintln!("error: {message}"),
        }
    }

    fn error(&self, error: JsError) {
        // React Native has logged the message already.
        let origin = self
            .sources
            .as_ref()
            .and_then(|sources| sources.find(&error.stack));
        let mut text = String::new();
        let stack = match origin {
            Some(origin) => {
                if let Some(code) = origin.code {
                    let code = if io::stderr().is_terminal() {
                        code
                    } else {
                        without_colors(&code)
                    };
                    let _ = writeln!(text, "{code}");
                }
                origin.stack
            }
            None => error.stack,
        };
        for frame in &stack {
            let _ = writeln!(text, "    at {}", describe(frame));
        }
        eprint!("{text}");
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

    fn link_requested(&self, request: LinkRequest) {
        links::handle(request);
    }

    fn reload_requested(&self) {
        let _ = self.proxy.send_event(Wake::Reload);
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

/// Removes the codes that tell a terminal which colors to use.
fn without_colors(text: &str) -> String {
    let mut parts = text.split("\x1b[");
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        plain.push_str(part.split_once('m').map_or("", |(_, rest)| rest));
    }
    plain
}
