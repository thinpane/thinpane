use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

use runtime::{Delegate, JsError, LogLevel, Runtime, WindowMetrics};

enum Event {
    Log(LogLevel, String),
    Error(JsError),
}

struct Recorder(Sender<Event>);

impl Delegate for Recorder {
    fn log(&self, level: LogLevel, message: String) {
        let _ = self.0.send(Event::Log(level, message));
    }

    fn error(&self, error: JsError) {
        let _ = self.0.send(Event::Error(error));
    }

    fn transaction_ready(&self) {}
}

fn run(source: &str) -> (Runtime, Receiver<Event>) {
    let (sender, events) = channel();
    let metrics = WindowMetrics {
        width: 400.0,
        height: 300.0,
        scale: 1.0,
    };
    let runtime = Runtime::new(Recorder(sender), metrics);
    runtime.load_script(source.as_bytes(), "test.js");
    (runtime, events)
}

fn next(events: &Receiver<Event>) -> Event {
    events
        .recv_timeout(Duration::from_secs(10))
        .expect("JavaScript reported nothing")
}

fn next_log(events: &Receiver<Event>) -> String {
    match next(events) {
        Event::Log(_, message) => message,
        Event::Error(error) => panic!("{error:?}"),
    }
}

#[test]
fn evaluates_javascript() {
    let (_runtime, events) = run("nativeLoggingHook(`${[1, 2, 3].map(n => n * 2)}`, 2)");
    match next(&events) {
        Event::Log(level, message) => {
            assert_eq!(level, LogLevel::Warning);
            assert_eq!(message, "2,4,6");
        }
        Event::Error(error) => panic!("{error:?}"),
    }
}

#[test]
fn passes_unicode_through() {
    let (_runtime, events) = run(r"nativeLoggingHook('ciào 👋 \ud83d', 1)");
    assert_eq!(next_log(&events), "ciào 👋 \u{fffd}");
}

#[test]
fn runs_timers_and_promises_in_order() {
    let (_runtime, events) = run("
        const log = message => nativeLoggingHook(message, 1);
        setTimeout(() => log('later'), 30);
        setTimeout(() => log('timer'), 0);
        clearTimeout(setTimeout(() => log('cancelled'), 5));
        Promise.resolve().then(() => log('promise'));
        log('script');
    ");
    let order: Vec<_> = (0..4).map(|_| next_log(&events)).collect();
    assert_eq!(order, ["script", "promise", "timer", "later"]);
}

#[test]
fn repeats_intervals_until_cleared() {
    let (_runtime, events) = run("
        let count = 0;
        const interval = setInterval(() => {
            nativeLoggingHook(`${++count}`, 1);
            if (count === 3) {
                clearInterval(interval);
                setTimeout(() => nativeLoggingHook('done', 1), 30);
            }
        }, 1);
    ");
    let order: Vec<_> = (0..4).map(|_| next_log(&events)).collect();
    assert_eq!(order, ["1", "2", "3", "done"]);
}

#[test]
fn reports_uncaught_errors() {
    let (_runtime, events) = run("function fail() { throw new Error('broken') }\nfail()");
    match next(&events) {
        Event::Error(error) => {
            assert!(error.is_fatal);
            assert!(error.message.contains("broken"), "{error:?}");
            assert_eq!(error.stack[0].function, "fail");
            assert_eq!(error.stack[0].line, 1);
        }
        Event::Log(_, message) => panic!("logged {message}"),
    }
}

#[test]
fn stops_with_work_pending() {
    let (runtime, events) = run("
        setInterval(() => {}, 1);
        setTimeout(() => {}, 1e9);
        nativeLoggingHook('ready', 1);
    ");
    next_log(&events);
    drop(runtime);
}
