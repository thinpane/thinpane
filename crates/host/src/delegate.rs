use runtime::{ColorScheme, Delegate, ImageRequest, JsError, LinkRequest, LogLevel};
use winit::event_loop::EventLoopProxy;

use crate::links;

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
}

pub struct HostDelegate {
    pub proxy: EventLoopProxy<Wake>,
}

impl Delegate for HostDelegate {
    fn log(&self, level: LogLevel, message: String) {
        match level {
            LogLevel::Trace | LogLevel::Info => println!("{message}"),
            LogLevel::Warning => eprintln!("warning: {message}"),
            LogLevel::Error => eprintln!("error: {message}"),
        }
    }

    fn error(&self, error: JsError) {
        eprintln!("error: {}", error.message);
        for frame in error.stack {
            eprintln!(
                "    at {} ({}:{}:{})",
                frame.function, frame.file, frame.line, frame.column
            );
        }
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
}
