//! Ghostty's terminal, `libghostty-vt`. All that's unsafe is in here.

#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    reason = "it's made from Ghostty's headers"
)]
mod bindings {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/lib/bindings.rs"));
}
mod input;
mod keys;
mod links;
mod screen;
mod selection;
#[cfg(test)]
mod tests;

use std::{cell::RefCell, ffi::c_void, mem, ptr, sync::Arc, time::Instant};

use bindings::*;
use parking_lot::Mutex;

pub use bindings::GhosttyColorRgb as Rgb;
pub use input::{Button, MouseEvent};
pub use links::Link;
pub use screen::{Cell, Cells, Cursor, CursorShape, Row, Screen, ScreenColors, Underline};
pub use selection::Drag;

use input::Encoders;
use selection::Gesture;

/// Programs copy text, and not files.
const MAX_COPIED_BYTES: usize = 1 << 20;
/// For each line of the history. Most take a lot less.
const MAX_LINE_BYTES: usize = 4096;

/// Modes that programs turn on, as in `CSI ? 2026 h`.
mod modes {
    pub const SIDE_MARGINS: u16 = 69;
    pub const ALTERNATE_SCROLL: u16 = 1007;
    pub const FOCUS_EVENTS: u16 = 1004;
    pub const SYNCHRONIZED_OUTPUT: u16 = 2026;
    pub const GRAPHEME_CLUSTERS: u16 = 2027;
    pub const COLOR_SCHEME_REPORTS: u16 = 2031;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
    /// Of a cell, in physical pixels.
    pub cell_width: u32,
    pub cell_height: u32,
}

/// In rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewport {
    /// How many there are above it.
    pub offset: u64,
    /// The largest offset, at the end.
    pub max_offset: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Colors {
    pub text: Rgb,
    pub background: Rgb,
    pub cursor: Option<Rgb>,
    /// The first 16. The others are always the same.
    pub palette: [Rgb; 16],
}

/// Something for the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    pub bytes: Vec<u8>,
    /// Whether the terminal sends it by itself, like its size, and not because of the user.
    pub is_answer: bool,
}

/// What happened while output was processed.
#[derive(Debug, Default)]
pub struct Effects {
    /// In order. Those next to each other are of different kinds.
    pub data: Vec<Data>,
    pub has_bell: bool,
    pub title: Option<String>,
    pub copied: Option<String>,
}

impl Effects {
    fn add(&mut self, bytes: &[u8], is_answer: bool) {
        if bytes.is_empty() {
            return;
        }
        match self.data.last_mut() {
            Some(last) if last.is_answer == is_answer => last.bytes.extend_from_slice(bytes),
            _ => self.data.push(Data {
                bytes: bytes.to_vec(),
                is_answer,
            }),
        }
    }
}

/// What Ghostty calls back with.
struct State {
    effects: Effects,
    /// Ghostty sends pastes like its answers.
    is_pasting: bool,
    size: Size,
    is_dark: bool,
    screen: Arc<Mutex<Screen>>,
    /// Since when the program wants the screen to stay as it is.
    held_since: Option<Instant>,
}

/// The screen and its history.
pub struct Terminal {
    raw: GhosttyTerminal,
    // Ghostty has a pointer to it.
    state: Box<RefCell<State>>,
    encoders: Encoders,
    gesture: Gesture,
}

// SAFETY: Ghostty's objects aren't tied to a thread, and a `&Terminal` changes nothing.
unsafe impl Send for Terminal {}

/// Only memory can run out, and then there's nothing else to do in Rust either.
#[track_caller]
fn check(result: GhosttyResult) {
    assert!(
        result == GHOSTTY_SUCCESS,
        "Ghostty's terminal failed: {result}"
    );
}

fn string(text: &[u8]) -> GhosttyString {
    GhosttyString {
        ptr: text.as_ptr(),
        len: text.len(),
    }
}

/// # Safety
///
/// It has to be one that Ghostty just gave.
unsafe fn bytes<'a>(text: GhosttyString) -> &'a [u8] {
    if text.len == 0 {
        &[]
    } else {
        // SAFETY: that's where it is.
        unsafe { std::slice::from_raw_parts(text.ptr, text.len) }
    }
}

impl Terminal {
    /// Keeps about as many lines above the screen as `history` says.
    pub fn new(size: Size, history: usize, can_copy: bool, screen: Arc<Mutex<Screen>>) -> Self {
        let mut raw = ptr::null_mut();
        // SAFETY: the pointer is valid.
        check(unsafe { ghostty_terminal_new(ptr::null(), &mut raw, size.columns, size.rows) });
        let state = Box::new(RefCell::new(State {
            effects: Effects::default(),
            is_pasting: false,
            size,
            is_dark: false,
            screen,
            held_since: None,
        }));
        let this = Self {
            raw,
            state,
            encoders: Encoders::new(),
            gesture: Gesture::new(),
        };
        let userdata: *const RefCell<State> = &*this.state;
        // SAFETY: these are the types of the options, which Ghostty's headers say. Functions and the
        // state are given as they are, and everything else by reference.
        unsafe {
            let set = |option, value: *const c_void| {
                check(ghostty_terminal_set(raw, option, value));
            };
            set(GHOSTTY_TERMINAL_OPT_USERDATA, userdata.cast());
            set(
                GHOSTTY_TERMINAL_OPT_WRITE_PTY,
                mem::transmute::<GhosttyTerminalWritePtyFn, *const c_void>(Some(on_data)),
            );
            set(
                GHOSTTY_TERMINAL_OPT_BELL,
                mem::transmute::<GhosttyTerminalBellFn, *const c_void>(Some(on_bell)),
            );
            set(
                GHOSTTY_TERMINAL_OPT_TITLE_CHANGED,
                mem::transmute::<GhosttyTerminalTitleChangedFn, *const c_void>(Some(on_title)),
            );
            set(
                GHOSTTY_TERMINAL_OPT_SIZE,
                mem::transmute::<GhosttyTerminalSizeFn, *const c_void>(Some(get_size)),
            );
            set(
                GHOSTTY_TERMINAL_OPT_COLOR_SCHEME,
                mem::transmute::<GhosttyTerminalColorSchemeFn, *const c_void>(Some(
                    get_color_scheme,
                )),
            );
            set(
                GHOSTTY_TERMINAL_OPT_RENDER_HOLD,
                mem::transmute::<GhosttyTerminalRenderHoldFn, *const c_void>(Some(on_hold)),
            );
            if can_copy {
                set(
                    GHOSTTY_TERMINAL_OPT_CLIPBOARD_WRITE,
                    mem::transmute::<GhosttyTerminalClipboardWriteFn, *const c_void>(Some(on_copy)),
                );
            }
        }
        this.set(
            GHOSTTY_TERMINAL_OPT_CLIPBOARD_WRITE_MAX_BYTES,
            &MAX_COPIED_BYTES,
        );
        this.set(GHOSTTY_TERMINAL_OPT_APC_MAX_BYTES, &MAX_COPIED_BYTES);
        this.set(
            GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES,
            &history.saturating_mul(MAX_LINE_BYTES),
        );
        this.set(GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_LINES, &history);
        this.set(
            GHOSTTY_TERMINAL_OPT_TERMINFO_NAME,
            &string(b"xterm-256color"),
        );
        // Emoji and accents take the cells that they're shown in.
        this.set(
            GHOSTTY_TERMINAL_OPT_MODE_DEFAULT,
            &GhosttyTerminalModeConfig {
                mode: modes::GRAPHEME_CLUSTERS,
                value: true,
            },
        );
        this.set_mode(modes::GRAPHEME_CLUSTERS, true);
        // Windows redraws the screen itself when the size changes.
        #[cfg(windows)]
        this.set(GHOSTTY_TERMINAL_OPT_RESIZE_PULL_SCROLLBACK, &false);
        this
    }

    /// Its type has to be the option's.
    fn set<T>(&self, option: GhosttyTerminalOption, value: &T) {
        let value: *const T = value;
        // SAFETY: Ghostty copies it.
        check(unsafe { ghostty_terminal_set(self.raw, option, value.cast()) });
    }

    /// The same, where it has to be `data`'s type. None if it has no value now.
    fn get<T>(&self, data: GhosttyTerminalData, mut value: T) -> Option<T> {
        let out: *mut T = &mut value;
        // SAFETY: that's where it's written to.
        let result = unsafe { ghostty_terminal_get(self.raw, data, out.cast()) };
        (result == GHOSTTY_SUCCESS).then_some(value)
    }

    fn mode(&self, mode: u16) -> bool {
        let config = GhosttyTerminalModeConfig { mode, value: false };
        self.get(GHOSTTY_TERMINAL_DATA_MODE, config)
            .is_some_and(|config| config.value)
    }

    fn set_mode(&self, mode: u16, value: bool) {
        self.set(
            GHOSTTY_TERMINAL_OPT_MODE,
            &GhosttyTerminalModeConfig { mode, value },
        );
    }

    /// Takes output, which can end anywhere.
    pub fn write(&mut self, output: &[u8]) {
        // SAFETY: Ghostty reads it before this returns.
        unsafe { ghostty_terminal_vt_write(self.raw, output.as_ptr(), output.len()) };
        if self.state.borrow().effects.title.is_some() {
            let empty = string(b"");
            let title = self
                .get(GHOSTTY_TERMINAL_DATA_TITLE, empty)
                .unwrap_or(empty);
            // SAFETY: it's there until the terminal changes.
            let title = String::from_utf8_lossy(unsafe { bytes(title) }).into_owned();
            self.state.borrow_mut().effects.title = Some(title);
        }
    }

    /// Whether the output so far doesn't end in the middle of something.
    pub fn is_between_sequences(&self) -> bool {
        self.get(GHOSTTY_TERMINAL_DATA_VT_GROUND, false) == Some(true)
    }

    /// What happened since the last call.
    pub fn take_effects(&mut self) -> Effects {
        mem::take(&mut self.state.borrow_mut().effects)
    }

    /// Adds something that the user did to the effects, for the program.
    pub fn send(&mut self, data: &[u8]) {
        self.state.borrow_mut().effects.add(data, false);
    }

    pub fn size(&self) -> Size {
        self.state.borrow().size
    }

    pub fn resize(&mut self, size: Size) {
        self.state.borrow_mut().size = size;
        // SAFETY: the sizes aren't zero.
        check(unsafe {
            ghostty_terminal_resize(
                self.raw,
                size.columns.max(1),
                size.rows.max(1),
                size.cell_width,
                size.cell_height,
            )
        });
    }

    pub fn reset(&mut self) {
        // SAFETY: the terminal is there.
        unsafe { ghostty_terminal_reset(self.raw) };
    }

    /// Removes the history and all but the line with the cursor. It has to be between sequences.
    /// If a program arranges the screen itself, that stays as it is.
    pub fn clear(&mut self) {
        if self.is_alternate() {
            return;
        }
        let rows = self.size().rows;
        let scrolls_whole =
            !self.mode(modes::SIDE_MARGINS) && self.setting("r") == Some(format!("1;{rows}"));
        if scrolls_whole && let Some(style) = self.setting("m") {
            let column = self.get(GHOSTTY_TERMINAL_DATA_CURSOR_X, 0_u16).unwrap_or(0) + 1;
            let row = self.get(GHOSTTY_TERMINAL_DATA_CURSOR_Y, 0_u16).unwrap_or(0);
            // Without a style, as what's removed would get its background.
            let mut commands = "\x1b[m".to_owned();
            if row > 0 {
                commands += &format!("\x1b[{row}S");
            }
            if rows > 1 {
                commands += "\x1b[2;1H\x1b[J";
            }
            commands += &format!("\x1b[1;{column}H\x1b[{style}m");
            self.write(commands.as_bytes());
        }
        self.write(b"\x1b[3J");
    }

    /// Asks for what a sequence has set, by how that ends, like programs can (DECRQSS).
    fn setting(&mut self, end: &str) -> Option<String> {
        let before = mem::take(&mut self.state.borrow_mut().effects.data);
        self.write(format!("\x1bP$q{end}\x1b\\").as_bytes());
        let answer = mem::replace(&mut self.state.borrow_mut().effects.data, before);
        let answer = answer.into_iter().flat_map(|data| data.bytes).collect();
        let answer = String::from_utf8(answer).ok()?;
        let value = answer.strip_prefix("\x1bP1$r")?.strip_suffix("\x1b\\")?;
        value.strip_suffix(end).map(str::to_owned)
    }

    pub fn set_colors(&mut self, colors: &Colors) {
        self.set(GHOSTTY_TERMINAL_OPT_COLOR_FOREGROUND, &colors.text);
        self.set(GHOSTTY_TERMINAL_OPT_COLOR_BACKGROUND, &colors.background);
        if let Some(cursor) = &colors.cursor {
            self.set(GHOSTTY_TERMINAL_OPT_COLOR_CURSOR, cursor);
        } else {
            // SAFETY: that's for none.
            check(unsafe {
                ghostty_terminal_set(self.raw, GHOSTTY_TERMINAL_OPT_COLOR_CURSOR, ptr::null())
            });
        }
        let mut palette = [Rgb::default(); 256];
        // SAFETY: it writes 256 of them.
        unsafe { ghostty_color_palette_default(palette.as_mut_ptr()) };
        palette[..16].copy_from_slice(&colors.palette);
        self.set(GHOSTTY_TERMINAL_OPT_COLOR_PALETTE, &palette);

        // SAFETY: these only read the colors.
        let is_dark = unsafe {
            ghostty_color_perceived_luminance(&colors.background)
                < ghostty_color_perceived_luminance(&colors.text)
        };
        let mut state = self.state.borrow_mut();
        let was_dark = mem::replace(&mut state.is_dark, is_dark);
        drop(state);
        if is_dark != was_dark && self.mode(modes::COLOR_SCHEME_REPORTS) {
            let scheme = to_scheme(is_dark);
            let report = encoded(|buffer, length, written| {
                // SAFETY: the buffer is as long as it says.
                unsafe { ghostty_color_scheme_report_encode(scheme, buffer, length, written) }
            });
            self.state.borrow_mut().effects.add(&report, true);
        }
    }

    /// Has the program know whether the terminal has the keyboard, if it asked for that.
    pub fn report_focus(&mut self, is_focused: bool) {
        if !self.mode(modes::FOCUS_EVENTS) {
            return;
        }
        let event = if is_focused {
            GHOSTTY_FOCUS_GAINED
        } else {
            GHOSTTY_FOCUS_LOST
        };
        let report = encoded(|buffer, length, written| {
            // SAFETY: the buffer is as long as it says.
            unsafe { ghostty_focus_encode(event, buffer, length, written) }
        });
        self.send(&report);
    }

    /// Whether a full-screen program has the screen, which has no history then.
    pub fn is_alternate(&self) -> bool {
        self.get(
            GHOSTTY_TERMINAL_DATA_ACTIVE_SCREEN,
            GHOSTTY_TERMINAL_SCREEN_PRIMARY,
        ) == Some(GHOSTTY_TERMINAL_SCREEN_ALTERNATE)
    }

    /// Whether the wheel is like the arrow keys.
    pub fn scrolls_with_arrows(&self) -> bool {
        self.is_alternate() && self.mode(modes::ALTERNATE_SCROLL)
    }

    pub fn viewport(&self) -> Viewport {
        let bar = GhosttyTerminalScrollbar {
            total: 0,
            offset: 0,
            len: 0,
        };
        let bar = self
            .get(GHOSTTY_TERMINAL_DATA_SCROLLBAR, bar)
            .unwrap_or(bar);
        let max_offset = bar.total.saturating_sub(bar.len);
        Viewport {
            offset: bar.offset.min(max_offset),
            max_offset,
        }
    }

    /// Shows the history from a row on. New output doesn't move that, except at the end.
    pub fn scroll_to(&mut self, row: u64) {
        let mut target = GhosttyTerminalScrollViewport {
            tag: GHOSTTY_TERMINAL_SCROLL_VIEWPORT_BOTTOM,
            value: GhosttyTerminalScrollViewportValue { _padding: [0; 2] },
        };
        if row < self.viewport().max_offset {
            target.tag = GHOSTTY_TERMINAL_SCROLL_VIEWPORT_ROW;
            target.value.row = usize::try_from(row).unwrap_or(usize::MAX);
        }
        // SAFETY: the value is the tag's.
        check(unsafe { ghostty_terminal_scroll_viewport(self.raw, target) });
    }

    /// Since when the program wants the screen to stay as it is, as it's still changing it.
    pub fn held_since(&self) -> Option<Instant> {
        self.state.borrow().held_since
    }

    /// Doesn't wait for the program any longer.
    pub fn release(&mut self) {
        self.set_mode(modes::SYNCHRONIZED_OUTPUT, false);
        self.state.borrow_mut().held_since = None;
    }

    /// Changes whenever there's something to compress.
    pub fn compression_activity(&self) -> u64 {
        let mut activity = 0;
        // SAFETY: the pointer is valid.
        check(unsafe { ghostty_terminal_compression_activity(self.raw, &mut activity) });
        activity
    }

    /// Makes the history that's further up take less memory, a part of it at a time. Returns
    /// whether there's more.
    pub fn compress(&mut self) -> bool {
        let mut result = GHOSTTY_TERMINAL_COMPRESSION_RESULT_COMPLETE;
        let mode = GHOSTTY_TERMINAL_COMPRESSION_MODE_INCREMENTAL;
        // SAFETY: the pointer is valid.
        let outcome = unsafe { ghostty_terminal_compress(self.raw, mode, &mut result) };
        outcome == GHOSTTY_SUCCESS && result == GHOSTTY_TERMINAL_COMPRESSION_RESULT_PENDING
    }

    /// The text of something that's selected, or of everything. Long lines are in one piece.
    fn text_of(&self, selection: Option<&GhosttySelection>) -> String {
        let mut formatter = ptr::null_mut();
        let mut text = ptr::null_mut();
        let mut length = 0;
        // SAFETY: the options have these types, the selection is from now, and the text is as long
        // as Ghostty says.
        unsafe {
            check(ghostty_formatter_terminal_new(
                ptr::null(),
                &mut formatter,
                self.raw,
            ));
            let set = |option, value: *const c_void| {
                check(ghostty_formatter_set(formatter, option, value));
            };
            let yes: *const bool = &true;
            let format: *const GhosttyFormatterFormat = &GHOSTTY_FORMATTER_FORMAT_PLAIN;
            set(GHOSTTY_FORMATTER_OPT_EMIT, format.cast());
            set(GHOSTTY_FORMATTER_OPT_UNWRAP, yes.cast());
            set(GHOSTTY_FORMATTER_OPT_TRIM, yes.cast());
            let selection = selection.map_or(ptr::null(), ptr::from_ref);
            set(GHOSTTY_FORMATTER_OPT_SELECTION, selection.cast());
            let result =
                ghostty_formatter_format_alloc(formatter, ptr::null(), &mut text, &mut length);
            ghostty_formatter_free(formatter);
            if result != GHOSTTY_SUCCESS {
                return String::new();
            }
            let copy = String::from_utf8_lossy(bytes(GhosttyString {
                ptr: text,
                len: length,
            }))
            .into_owned();
            ghostty_free(ptr::null(), text, length);
            copy
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.gesture.free(self.raw);
        // SAFETY: nothing else has it.
        unsafe { ghostty_terminal_free(self.raw) };
    }
}

// Bindgen makes them without it.
#[allow(clippy::derivable_impls)]
impl Default for Rgb {
    fn default() -> Self {
        Self { r: 0, g: 0, b: 0 }
    }
}

impl PartialEq for Rgb {
    fn eq(&self, other: &Self) -> bool {
        (self.r, self.g, self.b) == (other.r, other.g, other.b)
    }
}

impl Eq for Rgb {}

/// What an encoder writes. Most of it is short.
fn encoded(mut encode: impl FnMut(*mut u8, usize, *mut usize) -> GhosttyResult) -> Vec<u8> {
    let mut buffer = vec![0; 128];
    let mut written = 0;
    let mut result = encode(buffer.as_mut_ptr(), buffer.len(), &mut written);
    if result == GHOSTTY_OUT_OF_SPACE {
        buffer.resize(written, 0);
        result = encode(buffer.as_mut_ptr(), buffer.len(), &mut written);
    }
    buffer.truncate(if result == GHOSTTY_SUCCESS {
        written
    } else {
        0
    });
    buffer
}

fn to_scheme(is_dark: bool) -> GhosttyColorScheme {
    if is_dark {
        GHOSTTY_COLOR_SCHEME_DARK
    } else {
        GHOSTTY_COLOR_SCHEME_LIGHT
    }
}

/// # Safety
///
/// It has to be what the terminal was given.
unsafe fn state<'a>(userdata: *mut c_void) -> &'a RefCell<State> {
    // SAFETY: the terminal is there as long as it calls back.
    unsafe { &*userdata.cast::<RefCell<State>>() }
}

// SAFETY, for all of these: Ghostty calls them with what it was given, and with data that's there
// until they return.

unsafe extern "C" fn on_data(
    _: GhosttyTerminal,
    userdata: *mut c_void,
    data: *const u8,
    length: usize,
) {
    let data = GhosttyString {
        ptr: data,
        len: length,
    };
    let (state, data) = unsafe { (state(userdata), bytes(data)) };
    let mut state = state.borrow_mut();
    let is_answer = !state.is_pasting;
    state.effects.add(data, is_answer);
}

unsafe extern "C" fn on_bell(_: GhosttyTerminal, userdata: *mut c_void) {
    unsafe { state(userdata) }.borrow_mut().effects.has_bell = true;
}

unsafe extern "C" fn on_title(_: GhosttyTerminal, userdata: *mut c_void) {
    // It's read once all the output is processed.
    unsafe { state(userdata) }.borrow_mut().effects.title = Some(String::new());
}

unsafe extern "C" fn get_size(
    _: GhosttyTerminal,
    userdata: *mut c_void,
    out: *mut GhosttySizeReportSize,
) -> bool {
    let size = unsafe { state(userdata) }.borrow().size;
    unsafe {
        *out = GhosttySizeReportSize {
            rows: size.rows,
            columns: size.columns,
            cell_width: size.cell_width,
            cell_height: size.cell_height,
        };
    }
    true
}

unsafe extern "C" fn get_color_scheme(
    _: GhosttyTerminal,
    userdata: *mut c_void,
    out: *mut GhosttyColorScheme,
) -> bool {
    unsafe { *out = to_scheme(state(userdata).borrow().is_dark) };
    true
}

unsafe extern "C" fn on_hold(raw: GhosttyTerminal, userdata: *mut c_void, is_held: bool) {
    let mut state = unsafe { state(userdata) }.borrow_mut();
    if is_held {
        // That's what has to stay. More than that can be processed already when it's drawn.
        state.screen.lock().update_from(raw);
    }
    state.held_since = is_held.then(Instant::now);
}

unsafe extern "C" fn on_copy(
    _: GhosttyTerminal,
    userdata: *mut c_void,
    write: *const GhosttyClipboardWrite,
) {
    let write = unsafe { &*write };
    let contents = if write.contents_len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(write.contents, write.contents_len) }
    };
    let text = contents
        .iter()
        .find(|content| unsafe { bytes(content.mime) }.starts_with(b"text/plain"))
        .map(|content| String::from_utf8_lossy(unsafe { bytes(content.data) }).into_owned());
    let is_clipboard = write.location == GHOSTTY_CLIPBOARD_LOCATION_STANDARD;
    let text = text.filter(|text| is_clipboard && text.len() <= MAX_COPIED_BYTES);
    let result = if text.is_some() {
        GHOSTTY_CLIPBOARD_WRITE_RESULT_SUCCESS
    } else {
        GHOSTTY_CLIPBOARD_WRITE_RESULT_UNSUPPORTED
    };
    if let Some(text) = text {
        unsafe { state(userdata) }.borrow_mut().effects.copied = Some(text);
    }
    if let Some(reply) = write.reply {
        let answer = GhosttyClipboardWriteReply {
            size: size_of::<GhosttyClipboardWriteReply>(),
            result,
            remember: false,
        };
        unsafe { reply(write, &answer) };
    }
}
