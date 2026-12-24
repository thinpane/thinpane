use runtime::{Delegate, ImageSizePromise, ImageSource, JsError, LogLevel};
use winit::event_loop::EventLoopProxy;

/// What other threads ask of the main one.
pub enum Wake {
    /// The app needs a frame.
    Frame,
    /// More of an image was downloaded.
    ImageProgress,
    /// JavaScript wants to know how large an image is.
    ImageSize(ImageSource, ImageSizePromise),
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

    fn image_size_requested(&self, source: ImageSource, promise: ImageSizePromise) {
        let _ = self.proxy.send_event(Wake::ImageSize(source, promise));
    }
}
