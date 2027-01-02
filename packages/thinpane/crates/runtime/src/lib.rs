//! React Native's C++ runtime, driven from Rust.

mod app_components;
mod app_modules;
mod blobs;
mod bridge;
mod debugger;
mod delegate;
mod form;
mod promises;
mod requests;
mod sockets;
mod text;
mod transaction;

use std::sync::Arc;

use bytes::Bytes;
use cxx::{SharedPtr, UniquePtr};
use thinpane_native::{Native, internal::Event};
use thinpane_network::Client;
use thinpane_text::FontFile;
use url::Url;

use app_components::AppComponents;
use app_modules::AppModules;
use bridge::ffi;
use delegate::Events;
use requests::Requests;
use sockets::Sockets;
use transaction::Transaction;

pub use blobs::{Blob, Blobs};
pub use debugger::{Debugger, DebuggerEvent};
pub use delegate::{
    ClipboardRequest, Delegate, ImageRequest, LinkRequest, LogLevel, WindowRequest,
};
pub use ffi::{
    Accessibility, AccessibilityAction, Background, BlendMode, BorderStyle, BoxShadow, CacheMode,
    CachedImage, ColorScheme, ColorStop, CornerRadii, CornerRadius, Cursor, Directory, DragAction,
    DragEvent, EdgeColors, Edges, FileBlob, Filter, FilterKind, Frame, Gradient, GradientDirection,
    HttpHeader, Image, ImageSource, JsError, KeyPress, LayoutDirection, Length, LiveRegion,
    ModalAnimation, Modifiers, Offset, OptionalNumber, Outline, Paste, PointerAction, PointerEvent,
    PointerEvents, Preferences, RadialSize, Repeat, ResizeMode, ScrollPhase, Scrolling,
    SelectedRows, SelectionRole, SelectionRow, ShortcutOptions, Snapping, StackFrame,
    SubmitBehavior, TextCursor, TextInput, TextInputEvent, TextInputEventKind, TextLink,
    TextParagraph, TextRun, Toggle, Touch, TouchPhase, Transform, ViewData, WindowMetrics,
    WindowShape, WindowState,
};
pub use promises::{BooleanPromise, ImageQueryPromise, ImageSizePromise, TextPromise};
pub use text::TextContext;
pub use transaction::{ERRORS_ROOT_TAG, MountOperation, ROOT_TAG};

/// What JavaScript runs, as source code or compiled.
struct Script(Bytes);

impl Script {
    fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// A JavaScript runtime on its own thread. Dropping it stops the thread. Its windows are
/// known by the tags of their root views, which is [`ROOT_TAG`] for the main one.
pub struct Runtime {
    instance: UniquePtr<ffi::Instance>,
    blobs: Blobs,
    text: TextContext,
    /// Those of the app's modules.
    events: Vec<Arc<Event>>,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // Other threads can send them for as long as they like.
        for event in &self.events {
            event.end();
        }
    }
}

impl Runtime {
    /// Its requests share the client's connections and cookies. Text can use the
    /// fonts, besides the system's. JavaScript can use what's native in
    /// the app.
    pub fn new(
        delegate: impl Delegate + 'static,
        client: Arc<Client>,
        fonts: &[FontFile],
        metrics: WindowMetrics,
        preferences: Preferences,
        native: Native,
        debugger: Option<&Debugger>,
    ) -> Self {
        let blobs = Blobs::default();
        let text = TextContext::new(fonts);
        let modules = AppModules::new(native.modules, text.clone());
        let events = modules.all_events();
        let instance = ffi::new_instance(
            Box::new(Events(Box::new(delegate))),
            Box::new(Requests::new(client.clone())),
            Box::new(Sockets::new(client)),
            Box::new(blobs.clone()),
            Box::new(text.clone()),
            &metrics,
            &preferences,
            Box::new(modules),
            Box::new(AppComponents::new(native.components)),
            debugger.map_or_else(SharedPtr::null, |debugger| debugger.0.clone()),
        );
        Self {
            instance,
            blobs,
            text,
            events,
        }
    }

    /// The data of the app's blobs.
    pub fn blobs(&self) -> &Blobs {
        &self.blobs
    }

    /// Lays out text with the app's fonts too.
    pub fn text(&self) -> &TextContext {
        &self.text
    }

    /// Evaluates a script on the JavaScript thread, without waiting for it. The
    /// app's images are looked for next to its URL. Compiled scripts are used where they
    /// are, without a copy, until the runtime is dropped.
    pub fn load_script(&self, script: impl Into<Bytes>, url: &str) {
        self.instance
            .load_script(Box::new(Script(script.into())), url);
    }

    /// Shows the app registered under this name with `AppRegistry` in the main window, once
    /// the script has run.
    pub fn start_app(&self, name: &str) {
        self.instance.start_app(name);
    }

    /// Starts what shows errors in front of the app, unless it has already.
    pub fn start_errors(&self) {
        self.instance.start_errors();
    }

    /// Updates the app when its files change, as long as it runs. The script has to be
    /// from Metro, which has it at this URL.
    pub fn start_fast_refresh(&self, url: &Url) {
        let host = url.host_str().unwrap_or_default();
        let port = url.port_or_known_default().unwrap_or_default();
        self.instance.start_fast_refresh(url.path(), host, port);
    }

    /// Tells the app that a window it asked for is there, for it to put something in.
    pub fn open_window(&self, window: i32, metrics: WindowMetrics) {
        self.instance.open_window(window, &metrics);
    }

    /// Has to be called when one of those is gone, while no other thread uses its views.
    pub fn close_window(&self, window: i32) {
        self.instance.close_window(window);
    }

    pub fn resize(&self, window: i32, metrics: WindowMetrics) {
        self.instance.resize(window, &metrics);
    }

    /// Tells the app whether any of its windows can be seen, at least in part.
    pub fn set_visible(&self, is_visible: bool) {
        self.instance.set_visible(is_visible);
    }

    /// Has [`Delegate::finished`] called once JavaScript has done what it was told until
    /// now, and what follows from that, with the tasks of modules and the requests that
    /// send something. It doesn't wait for timers that aren't due.
    pub fn finish(&self) {
        self.instance.finish();
    }

    /// Tells the app that its windows got or lost the keyboard.
    pub fn set_focused(&self, is_focused: bool) {
        self.instance.set_focused(is_focused);
    }

    /// Has to be called when the user changes them. Telling it the same again does nothing.
    pub fn set_preferences(&self, preferences: Preferences) {
        self.instance.set_preferences(&preferences);
    }

    /// Whether there are assistive tools, like screen readers. There are none at first.
    pub fn set_assisted(&self, is_assisted: bool) {
        self.instance.set_assisted(is_assisted);
    }

    /// Has to be called when it changes. It's neither maximized nor full screen at first.
    pub fn set_window_state(&self, window: i32, state: WindowState) {
        self.instance.set_window_state(window, &state);
    }

    /// Takes what changed in a window's tree of views since the last call, to apply all
    /// at once and in order.
    pub fn take_transaction(&self, window: i32) -> Vec<MountOperation> {
        let mut transaction = Transaction {
            operations: Vec::new(),
            text: self.text.clone(),
        };
        self.instance.take_transaction(window, &mut transaction);
        transaction.operations
    }

    /// The tags of a window's views in the order they're read, as of the last transaction. Some of
    /// them aren't mounted.
    pub fn reading_order(&self, window: i32) -> Vec<i32> {
        self.instance.reading_order(window)
    }

    /// Tells the app what the user did in a `TextInput`.
    pub fn text_input(&self, tag: i32, event: &TextInputEvent) {
        self.instance.text_input(tag, event);
    }

    /// Tells the app what was pasted in a `TextInput`, before that changes.
    pub fn pasted(&self, tag: i32, paste: &Paste) {
        self.instance.pasted(tag, paste);
    }

    /// Tells the app about files that another app drags over a view, or drops on it.
    pub fn drag(&self, event: &DragEvent) {
        self.instance.drag(event);
    }

    /// Tells the app about a touch. Only views from transactions already taken can be
    /// touched.
    pub fn touch(&self, touch: Touch) {
        self.instance.touch(&touch);
    }

    /// Tells the app about the mouse or a finger. It learns from this what's hovered.
    pub fn pointer(&self, event: PointerEvent) {
        self.instance.pointer(&event);
    }

    /// The view that uses fingers itself, like a slider. Fingers on it shouldn't scroll
    /// anything then.
    pub fn scroll_blocker(&self) -> Option<i32> {
        Some(self.instance.scroll_blocker()).filter(|tag| *tag != 0)
    }

    /// Tells the app that a view got the focus or lost it.
    pub fn focus_changed(&self, tag: i32, is_focused: bool) {
        self.instance.focus_changed(tag, is_focused);
    }

    /// Asks a list for the text of what's selected in it, which it writes to the clipboard, or
    /// shares with [`ClipboardRequest::Share`].
    pub fn copy_rows(&self, list: i32, rows: &SelectedRows, is_shared: bool) {
        self.instance.copy_rows(list, rows, is_shared);
    }

    /// Tells a list that the selection ends in rows that aren't mounted any more. It says
    /// where they are from then on, in [`ViewData::selection_rows`].
    pub fn rows_unmounted(&self, list: i32, ids: &[String]) {
        self.instance.rows_unmounted(list, ids);
    }

    /// Presses a view without touching it, as with a key.
    pub fn press(&self, tag: i32) {
        self.instance.press(tag);
    }

    /// Tells the app that the user wants to close a modal.
    pub fn request_close(&self, tag: i32) {
        self.instance.request_close(tag);
    }

    /// Presses a view or a link in a `Text` for an assistive tool.
    pub fn activate(&self, tag: i32) {
        self.instance.activate(tag);
    }

    /// Does one of a view's [`Accessibility::actions`].
    pub fn accessibility_action(&self, tag: i32, name: &str) {
        self.instance.accessibility_action(tag, name);
    }

    /// Tells the app about a key, for the view that has the focus.
    pub fn key(&self, tag: i32, key: &KeyPress) {
        self.instance.key(tag, key);
    }

    /// Tells the app that the keys of a shortcut were pressed.
    pub fn shortcut(&self, id: i32) {
        self.instance.shortcut(id);
    }

    /// Tells the app which window the user is using, whenever one gets the keyboard.
    pub fn window_focused(&self, window: i32) {
        self.instance.window_focused(window);
    }

    /// Asks the app what to do when the user closes a window, if it wants that.
    pub fn ask_to_close(&self, window: i32) {
        self.instance.ask_to_close(window);
    }

    /// Tells the app how far a `ScrollView` is scrolled. It needs to know where
    /// views are.
    pub fn scrolled(&self, tag: i32, offset: Offset) {
        self.instance.scrolled(tag, offset);
    }

    /// Tells the app that the user starts to drag the content of a `ScrollView`, or that it
    /// starts or stops moving by itself.
    pub fn scroll_phase(&self, tag: i32, phase: ScrollPhase, offset: Offset) {
        self.instance.scroll_phase(tag, phase, offset);
    }

    /// Tells the app that the user stops dragging the content of a `ScrollView`, which
    /// goes on to a target at a velocity in logical pixels a millisecond.
    pub fn scroll_let_go(&self, tag: i32, offset: Offset, velocity: Offset, target: Offset) {
        self.instance.scroll_let_go(tag, offset, velocity, target);
    }

    /// Tells the app how far fingers on a touchpad pulled a `RefreshControl` down, in logical
    /// pixels, and whether they were lifted there.
    pub fn pulled(&self, tag: i32, distance: f32, is_over: bool) {
        self.instance.pulled(tag, distance, is_over);
    }

    /// Tells the app that an `Image` starts to load.
    pub fn image_loading(&self, tag: i32) {
        self.instance.image_loading(tag);
    }

    /// Tells the app how many bytes of an `Image` were downloaded.
    pub fn image_progressed(&self, tag: i32, loaded: u64, total: u64) {
        self.instance.image_progressed(tag, loaded, total);
    }

    /// Tells the app that an `Image`, or that of a component of its own, was loaded, with the
    /// size of its file in pixels.
    pub fn image_loaded(&self, tag: i32, uri: &str, (width, height): (u32, u32)) {
        self.instance.image_loaded(tag, uri, width, height);
    }

    /// Tells the app why an `Image` can't be shown. `status` is what the server
    /// answered with, or zero if that isn't why.
    pub fn image_failed(&self, tag: i32, reason: &str, status: u16) {
        self.instance.image_failed(tag, reason, status);
    }

    /// Moves animations on to the current time, if there are any. What that
    /// changes, and what follows scrolling, is in the next transaction. It has to
    /// be called whenever a frame is drawn, on the thread that reports scrolling. With
    /// several windows, that's for the frames of one of them.
    pub fn run_animations(&self) {
        self.instance.run_animations();
    }

    /// Runs what JavaScript passed to `requestAnimationFrame`, if anything. It
    /// has to be called whenever a frame is drawn, of one window like above.
    pub fn start_frame(&self) {
        self.instance.start_frame();
    }
}
