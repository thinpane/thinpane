//! What the runtime tells those who run it.

use cxx::UniquePtr;

use crate::{
    ffi::{self, ColorScheme, ImageSource, JsError, ShortcutOptions, WindowShape},
    promises::{BooleanPromise, ImageQueryPromise, ImageSizePromise, TextPromise},
};

/// What the runtime reports back. Methods are called on the JavaScript thread,
/// except `transaction_ready` and `frame_requested`, which can be called on any. A
/// `window` is the tag of its root view.
pub trait Delegate: Send + Sync {
    fn log(&self, level: LogLevel, message: String);
    fn error(&self, error: JsError);
    /// The app changed: [`Runtime::take_transaction`] has something to return for this
    /// window.
    fn transaction_ready(&self, window: i32);
    /// JavaScript or an animation waits for a frame: [`Runtime::start_frame`] and
    /// [`Runtime::run_animations`] have to be called.
    fn frame_requested(&self);
    /// Nothing is left to do after [`Runtime::finish`].
    fn finished(&self);
    fn image_requested(&self, request: ImageRequest);
    /// The app wants to look light or dark, or like the system again.
    fn color_scheme_chosen(&self, color_scheme: Option<ColorScheme>);
    fn clipboard_requested(&self, request: ClipboardRequest);
    fn link_requested(&self, request: LinkRequest);
    /// The app wants screen readers to say something, and to stop what they're saying for it
    /// if it's urgent.
    fn announcement_requested(&self, text: String, is_urgent: bool);
    /// The app wants to start again. It only does in development mode.
    fn reload_requested(&self);
    /// There's an error to show in the window, with [`Runtime::start_errors`]. It only
    /// happens in development mode.
    fn errors_requested(&self);
    /// The app wants to hear of some keys in a window, like `Mod+K`, with
    /// [`Runtime::shortcut`]. Fails if they don't make sense. A greater `id` is newer.
    fn add_shortcut(
        &self,
        window: i32,
        id: i32,
        keys: &str,
        options: ShortcutOptions,
    ) -> Result<(), String>;
    fn remove_shortcut(&self, window: i32, id: i32);
    fn window_requested(&self, window: i32, request: WindowRequest);
}

/// What JavaScript wants of a window.
pub enum WindowRequest {
    /// [`Runtime::open_window`] has to be called once it's there. It has the app's title if
    /// there is none.
    Open(Option<String>, WindowShape),
    /// The app's again if there is none.
    SetTitle(Option<String>),
    /// Whether [`Runtime::ask_to_close`] has to be called instead of closing it.
    AskBeforeClosing(bool),
    /// The app has been asked, and decides itself what to do.
    Asked,
    Close,
    Minimize,
    /// Or to its usual size.
    Maximize(bool),
    /// Or in a window again.
    FullScreen(bool),
    /// The last press was on the app's own title bar, and on nothing in it.
    PressTitleBar,
    /// To show the system's menu for the window where the mouse is.
    ShowMenu,
}

/// What JavaScript wants of an image besides showing it.
pub enum ImageRequest {
    /// How large it is.
    Size(ImageSource, ImageSizePromise),
    /// To have it on disk already when it's shown.
    Prefetch(ImageSource, BooleanPromise),
    /// Which of these are in memory or on disk.
    Query(Vec<String>, ImageQueryPromise),
}

/// What JavaScript wants done with the clipboard.
pub enum ClipboardRequest {
    Write(String),
    /// Lets the middle mouse button paste what was selected.
    Share(String),
    /// What's read is empty if there's no text.
    Read(TextPromise),
}

/// What JavaScript wants done with an address.
pub enum LinkRequest {
    /// Opens it in the user's browser, or the app for its kind.
    Open(String, BooleanPromise),
    /// Whether there is one.
    Check(String, BooleanPromise),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Info,
    Warning,
    Error,
}

pub struct Events(pub Box<dyn Delegate>);

impl Events {
    pub fn log(&self, level: u32, message: String) {
        let level = match level {
            0 => LogLevel::Trace,
            1 => LogLevel::Info,
            2 => LogLevel::Warning,
            _ => LogLevel::Error,
        };
        self.0.log(level, message);
    }

    pub fn error(&self, error: JsError) {
        self.0.error(error);
    }

    pub fn transaction_ready(&self, window: i32) {
        self.0.transaction_ready(window);
    }

    pub fn frame_requested(&self) {
        self.0.frame_requested();
    }

    pub fn finished(&self) {
        self.0.finished();
    }

    pub fn image_size_requested(
        &self,
        source: ImageSource,
        promise: UniquePtr<ffi::ImageSizePromise>,
    ) {
        let request = ImageRequest::Size(source, ImageSizePromise(promise));
        self.0.image_requested(request);
    }

    pub fn image_prefetch_requested(
        &self,
        source: ImageSource,
        promise: UniquePtr<ffi::BooleanPromise>,
    ) {
        let request = ImageRequest::Prefetch(source, BooleanPromise(promise));
        self.0.image_requested(request);
    }

    pub fn image_query_requested(
        &self,
        uris: Vec<String>,
        promise: UniquePtr<ffi::ImageQueryPromise>,
    ) {
        let request = ImageRequest::Query(uris, ImageQueryPromise(promise));
        self.0.image_requested(request);
    }

    pub fn color_scheme_chosen(&self, is_chosen: bool, color_scheme: ColorScheme) {
        self.0
            .color_scheme_chosen(is_chosen.then_some(color_scheme));
    }

    pub fn announcement_requested(&self, text: String, is_urgent: bool) {
        self.0.announcement_requested(text, is_urgent);
    }

    pub fn reload_requested(&self) {
        self.0.reload_requested();
    }

    pub fn errors_requested(&self) {
        self.0.errors_requested();
    }

    pub fn add_shortcut(
        &self,
        window: i32,
        id: i32,
        keys: String,
        options: ShortcutOptions,
    ) -> Result<(), String> {
        self.0.add_shortcut(window, id, &keys, options)
    }

    pub fn remove_shortcut(&self, window: i32, id: i32) {
        self.0.remove_shortcut(window, id);
    }

    pub fn window_open_requested(
        &self,
        window: i32,
        is_titled: bool,
        title: String,
        shape: WindowShape,
    ) {
        let request = WindowRequest::Open(is_titled.then_some(title), shape);
        self.0.window_requested(window, request);
    }

    pub fn window_title_chosen(&self, window: i32, is_chosen: bool, title: String) {
        let request = WindowRequest::SetTitle(is_chosen.then_some(title));
        self.0.window_requested(window, request);
    }

    pub fn window_asks_before_closing(&self, window: i32, asks: bool) {
        let request = WindowRequest::AskBeforeClosing(asks);
        self.0.window_requested(window, request);
    }

    pub fn window_asked(&self, window: i32) {
        self.0.window_requested(window, WindowRequest::Asked);
    }

    pub fn window_close_requested(&self, window: i32) {
        self.0.window_requested(window, WindowRequest::Close);
    }

    pub fn window_minimize_requested(&self, window: i32) {
        self.0.window_requested(window, WindowRequest::Minimize);
    }

    pub fn window_maximize_requested(&self, window: i32, is_maximized: bool) {
        let request = WindowRequest::Maximize(is_maximized);
        self.0.window_requested(window, request);
    }

    pub fn window_full_screen_requested(&self, window: i32, is_full_screen: bool) {
        let request = WindowRequest::FullScreen(is_full_screen);
        self.0.window_requested(window, request);
    }

    pub fn window_title_bar_pressed(&self, window: i32) {
        self.0
            .window_requested(window, WindowRequest::PressTitleBar);
    }

    pub fn window_menu_requested(&self, window: i32) {
        self.0.window_requested(window, WindowRequest::ShowMenu);
    }

    pub fn clipboard_write_requested(&self, text: String) {
        self.0.clipboard_requested(ClipboardRequest::Write(text));
    }

    pub fn clipboard_share_requested(&self, text: String) {
        self.0.clipboard_requested(ClipboardRequest::Share(text));
    }

    pub fn clipboard_read_requested(&self, promise: UniquePtr<ffi::TextPromise>) {
        let request = ClipboardRequest::Read(TextPromise(promise));
        self.0.clipboard_requested(request);
    }

    pub fn link_open_requested(&self, url: String, promise: UniquePtr<ffi::BooleanPromise>) {
        let request = LinkRequest::Open(url, BooleanPromise(promise));
        self.0.link_requested(request);
    }

    pub fn link_check_requested(&self, url: String, promise: UniquePtr<ffi::BooleanPromise>) {
        let request = LinkRequest::Check(url, BooleanPromise(promise));
        self.0.link_requested(request);
    }
}
