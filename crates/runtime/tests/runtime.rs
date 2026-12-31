use std::{
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use thinpane_native::Native;
use thinpane_runtime::{
    ClipboardRequest, ColorScheme, Delegate, ImageRequest, JsError, LayoutDirection, LinkRequest,
    LogLevel, Preferences, Runtime, ShortcutOptions, WindowMetrics, WindowRequest,
};

enum Event {
    Log(LogLevel, String),
    Error(JsError),
    FrameRequested,
}

struct Recorder(Sender<Event>);

impl Delegate for Recorder {
    fn log(&self, level: LogLevel, message: String) {
        let _ = self.0.send(Event::Log(level, message));
    }

    fn error(&self, error: JsError) {
        let _ = self.0.send(Event::Error(error));
    }

    fn transaction_ready(&self, _: i32) {}

    fn frame_requested(&self) {
        let _ = self.0.send(Event::FrameRequested);
    }

    fn finished(&self) {}

    fn image_requested(&self, _: ImageRequest) {
        unreachable!("no app here asks for one");
    }

    fn color_scheme_chosen(&self, _: Option<ColorScheme>) {}

    fn announcement_requested(&self, _: String, _: bool) {}

    fn reload_requested(&self) {}

    fn errors_requested(&self) {}

    fn add_shortcut(&self, _: i32, _: i32, _: &str, _: ShortcutOptions) -> Result<(), String> {
        unreachable!("no app here asks for one");
    }

    fn remove_shortcut(&self, _: i32, _: i32) {}

    fn window_requested(&self, _: i32, _: WindowRequest) {}

    fn clipboard_requested(&self, _: ClipboardRequest) {
        unreachable!("no app here asks for it");
    }

    fn link_requested(&self, _: LinkRequest) {
        unreachable!("no app here asks for one");
    }
}

fn run(source: &str) -> (Runtime, Receiver<Event>) {
    let (sender, events) = channel();
    let metrics = WindowMetrics {
        width: 400.0,
        height: 300.0,
        screen_width: 800.0,
        screen_height: 600.0,
        scale: 1.0,
        font_scale: 1.0,
        direction: LayoutDirection::LeftToRight,
    };
    let runtime = Runtime::new(
        Recorder(sender),
        Arc::default(),
        &[],
        metrics,
        Preferences {
            color_scheme: ColorScheme::Light,
            reduced_motion: false,
            high_contrast: false,
            accent_color: 0xff12_3456,
            accent_text_color: 0xffff_ffff,
        },
        Native::default(),
        None,
    );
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
        _ => panic!("expected a message"),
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
        _ => panic!("expected a message"),
    }
}

#[test]
fn passes_unicode_through() {
    let (_runtime, events) = run(r"nativeLoggingHook('ciào 👋 \ud83d', 1)");
    assert_eq!(next_log(&events), "ciào 👋 \u{fffd}");
}

#[test]
fn formats_for_languages() {
    let (_runtime, events) = run(r"
        const log = text => nativeLoggingHook(text, 1);
        log((1234567.891).toLocaleString('de'));
        log((1234.5).toLocaleString('ja', {style: 'currency', currency: 'JPY'}));
        log((0.256).toLocaleString('en', {style: 'percent'}));
        log(new Intl.NumberFormat('en', {notation: 'compact'}).format(1234));
        log(new Intl.NumberFormat('ar-EG').format(-12));
        const date = new Date(Date.UTC(2025, 6, 1, 14, 5));
        const show = (language, options) =>
            log(date.toLocaleString(language, {timeZone: 'UTC', ...options}));
        show('it', {dateStyle: 'long'});
        show('en-US', {timeStyle: 'short', hour12: false});
        show('en-GB', {weekday: 'short', day: 'numeric', month: 'short'});
        show('it', {timeZone: 'Asia/Tokyo', timeStyle: 'short'});
        log(new Intl.DateTimeFormat('de', {timeZone: 'UTC', dateStyle: 'short'})
            .formatToParts(date).map(part => part.type).join(' '));
        log('istanbul'.toLocaleUpperCase('tr'));
        log(['z', 'ä', 'a'].sort((a, b) => a.localeCompare(b, 'de')).join(''));
        log(['z', 'ä', 'a'].sort((a, b) => a.localeCompare(b, 'sv')).join(''));
    ");
    for expected in [
        "1.234.567,891",
        "￥1,235",
        "26%",
        "1.2K",
        "\u{61c}-١٢",
        "1 luglio 2025",
        "14:05",
        "Tue 1 Jul",
        "23:05",
        "day literal month literal year",
        "İSTANBUL",
        "aäz",
        "azä",
    ] {
        // Older versions of ICU, like the one in Windows, have a comma there.
        let text = next_log(&events).replace("Tue, ", "Tue ");
        assert_eq!(text, expected);
    }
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
fn runs_animations_when_a_frame_starts() {
    let (runtime, events) = run("
        const log = message => nativeLoggingHook(message, 1);
        requestAnimationFrame(first => {
            cancelAnimationFrame(cancelled);
            requestAnimationFrame(next => log(`next ${next > first}`));
            log('first');
        });
        const cancelled = requestAnimationFrame(() => log('cancelled'));
        requestAnimationFrame(() => log('last'));
        setTimeout(() => log('timer'), 30);
    ");
    assert!(matches!(next(&events), Event::FrameRequested));
    assert_eq!(next_log(&events), "timer");

    runtime.start_frame();
    assert!(matches!(next(&events), Event::FrameRequested));
    assert_eq!(next_log(&events), "first");
    assert_eq!(next_log(&events), "last");

    runtime.start_frame();
    assert_eq!(next_log(&events), "next true");
    // Nothing waits for this one.
    runtime.start_frame();
    assert!(events.recv_timeout(Duration::from_millis(100)).is_err());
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
        _ => panic!("expected an error"),
    }
}

#[test]
fn reports_errors_after_the_first() {
    let (_runtime, events) = run("
        function fail(name) { throw new Error(name) }
        setTimeout(() => fail('first'), 0);
        setTimeout(() => fail('second'), 10);
        setTimeout(() => nativeLoggingHook('done', 1), 20);
    ");
    for name in ["first", "second"] {
        match next(&events) {
            Event::Error(error) => {
                assert!(error.is_fatal);
                assert!(error.message.contains(name), "{error:?}");
                assert_eq!(error.stack[0].function, "fail");
                assert_eq!(error.stack[0].line, 2);
            }
            _ => panic!("expected an error"),
        }
    }
    assert_eq!(next_log(&events), "done");
}

#[test]
fn keeps_waiting_work_after_an_error() {
    let (runtime, events) = run("
        const end = Date.now() + 100;
        while (Date.now() < end) {}
        throw new Error('broken');
    ");
    // It waits for the one above.
    runtime.load_script(b"nativeLoggingHook('next', 1)", "next.js");
    assert!(matches!(next(&events), Event::Error(_)));
    assert_eq!(next_log(&events), "next");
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
