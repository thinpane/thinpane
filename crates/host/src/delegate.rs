use runtime::{Delegate, JsError, LogLevel};
use winit::event_loop::EventLoopProxy;

/// Tells the main thread that the app needs a frame.
#[derive(Debug)]
pub struct FrameNeeded;

pub struct HostDelegate(pub EventLoopProxy<FrameNeeded>);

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
        let _ = self.0.send_event(FrameNeeded);
    }

    fn frame_requested(&self) {
        let _ = self.0.send_event(FrameNeeded);
    }
}
