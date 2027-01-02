//! What views of components do with the keyboard, the mouse and scrolling.

use std::ops::Range;

use kurbo::{Point, Rect, Vec2};
use thinpane_text::{Span, SpanPosition};

/// What a view does when the user types in it, uses the mouse on it or scrolls it, like React
/// Native's `TextInput`. It gets the keyboard once it has the focus, which takes the `focusable`
/// property.
///
/// All of these are called on the thread with the app's windows, so they have to be quick.
pub trait Input: Send + Sync {
    /// Whether it gets the keyboard now, which it also loses with the window. It's called again
    /// when the view's properties change.
    fn set_focused(&self, _is_focused: bool) {}

    /// A key was pressed, or is held. The app's shortcuts that work while typing come first.
    fn press_key(&self, _key: &Key) -> KeyUse {
        KeyUse::None
    }

    fn release_key(&self, _key: &Key) {}

    /// Shows what an input method hasn't finished, with a part of it marked, or nothing if it's
    /// empty.
    fn compose(&self, _text: &str, _marked: Option<Range<usize>>) {}

    /// Types what an input method finished.
    fn commit(&self, _text: &str) {}

    /// Where text is typed, if it can be. Input methods need it, and the menu.
    fn cursor(&self) -> Option<TextCursor> {
        None
    }

    /// Returns whether it has a use for that. Otherwise, the right button opens a menu, and the
    /// middle one pastes on Linux. While a button is held, it hears of the mouse wherever it goes.
    fn mouse(&self, _mouse: &Mouse) -> bool {
        false
    }

    /// What the mouse looks like where it was last. Without one, the `cursor` style says it.
    fn mouse_cursor(&self) -> Option<MouseCursor> {
        None
    }

    /// Returns whether it has a use for the wheel, or the same on a touchpad. Otherwise, that
    /// scrolls.
    fn wheel(&self, _wheel: &Wheel) -> bool {
        false
    }

    /// How far it's scrolled, if it can be. It has scrollbars then, and can be swiped.
    fn scroll(&self) -> Option<Scroll> {
        None
    }

    fn scroll_to(&self, _offset: Vec2) {}

    /// What's copied.
    fn selected_text(&self) -> Option<String> {
        None
    }

    fn select_all(&self) {}

    fn paste(&self, _text: &str) {}

    /// What's shown, for screen readers and `thinpane drive`. They take it for a terminal, which
    /// is the only kind of text that they can read without labels.
    fn text(&self) -> Option<ShownText> {
        None
    }
}

/// Named like in `KeyboardEvent` on the web.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Key {
    /// What it types, or its name.
    pub key: String,
    /// Where it is, as the name of the one that's there on an American keyboard.
    pub code: String,
    /// What it types now, if it does. Ctrl, Alt and Command make no difference.
    pub text: Option<String>,
    /// What it would type without any other key.
    pub unmodified: Option<char>,
    /// The lowercase letter or the digit that it is in shortcuts. Keyboards that can't type those,
    /// like Cyrillic ones, have them where an American one does.
    pub shortcut: Option<char>,
    pub modifiers: Modifiers,
    pub is_repeated: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Command on macOS.
    pub meta: bool,
}

/// What a view does with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyUse {
    /// It does what it does anywhere, like moving the focus or scrolling.
    None,
    Used,
    /// It copies what's selected.
    Copy,
    /// It pastes, which comes with [`Input::paste`].
    Paste,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextCursor {
    /// In the view, in logical pixels.
    pub area: Rect,
    /// Then [`Context::shows_cursor`](crate::Context::shows_cursor) changes, until it isn't used
    /// for a while.
    pub blinks: bool,
    /// A cursor that moved or typed something has another one, and doesn't disappear right then.
    pub version: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mouse {
    pub action: MouseAction,
    /// The one that was pressed or let go, or that's held.
    pub button: Option<MouseButton>,
    /// In the view, in logical pixels. It can be out of it while a button is held.
    pub position: Point,
    /// How many times in a row it was pressed in the same place.
    pub clicks: u32,
    pub modifiers: Modifiers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Press,
    Release,
    Move,
    /// It's over something else now.
    Leave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseCursor {
    Default,
    Text,
    Pointer,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wheel {
    /// How far that scrolls down and to the right, in logical pixels.
    pub delta: Vec2,
    /// In the view, in logical pixels.
    pub position: Point,
    pub modifiers: Modifiers,
}

/// In logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scroll {
    /// How far its content moved up and to the left.
    pub offset: Vec2,
    /// How far that can be.
    pub range: Vec2,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShownText {
    pub text: String,
    /// Its lines, in the view.
    pub spans: Vec<Span>,
    /// Where the text cursor is.
    pub cursor: Option<SpanPosition>,
}
