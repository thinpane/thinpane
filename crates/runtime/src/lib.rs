//! React Native's C++ runtime, driven from Rust.

use cxx::UniquePtr;

pub use ffi::{JsError, StackFrame};

#[cxx::bridge(namespace = "host")]
mod ffi {
    /// An error JavaScript didn't catch.
    #[derive(Debug, Clone)]
    struct JsError {
        message: String,
        stack: Vec<StackFrame>,
        is_fatal: bool,
    }

    #[derive(Debug, Clone)]
    struct StackFrame {
        function: String,
        file: String,
        line: i32,
        column: i32,
    }

    extern "Rust" {
        type Events;
        fn log(&self, level: u32, message: String);
        fn error(&self, error: JsError);
    }

    unsafe extern "C++" {
        include!("instance.h");
        type Instance;
        fn new_instance(events: Box<Events>) -> UniquePtr<Instance>;
        fn load_script(&self, source: &[u8], url: &str);
    }
}

/// What the runtime reports back. Methods are called on the JavaScript thread.
pub trait Delegate: Send + Sync {
    fn log(&self, level: LogLevel, message: String);
    fn error(&self, error: JsError);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Info,
    Warning,
    Error,
}

struct Events(Box<dyn Delegate>);

impl Events {
    fn log(&self, level: u32, message: String) {
        let level = match level {
            0 => LogLevel::Trace,
            1 => LogLevel::Info,
            2 => LogLevel::Warning,
            _ => LogLevel::Error,
        };
        self.0.log(level, message);
    }

    fn error(&self, error: JsError) {
        self.0.error(error);
    }
}

/// A JavaScript runtime on its own thread. Dropping it stops the thread.
pub struct Runtime(UniquePtr<ffi::Instance>);

impl Runtime {
    pub fn new(delegate: impl Delegate + 'static) -> Self {
        Self(ffi::new_instance(Box::new(Events(Box::new(delegate)))))
    }

    /// Evaluates a script on the JavaScript thread, without waiting for it.
    pub fn load_script(&self, source: &[u8], url: &str) {
        self.0.load_script(source, url);
    }
}
