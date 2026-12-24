//! The system's input method, which types what the keyboard has no keys for: other
//! writing systems, accents and emoji.

use kurbo::Rect;
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    window::{ImePurpose, Window},
};

#[derive(Default)]
pub struct InputMethod {
    /// What it types into.
    field: Option<Field>,
    /// Where it was told that the cursor is.
    area: Option<Rect>,
    /// What the user saw when a text was left unfinished, which is kept.
    kept: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub tag: i32,
    pub is_secret: bool,
}

impl InputMethod {
    /// Tells it which `TextInput` has the focus. If a text was left unfinished, it
    /// starts again.
    pub fn set_field(&mut self, window: &Window, field: Option<Field>, unfinished: Option<String>) {
        if self.field == field && unfinished.is_none() {
            return;
        }
        if self.field.is_some() {
            window.set_ime_allowed(false);
        }
        if let Some(field) = field {
            window.set_ime_purpose(if field.is_secret {
                ImePurpose::Password
            } else {
                ImePurpose::Normal
            });
            window.set_ime_allowed(true);
        }
        self.field = field;
        self.area = None;
        if unfinished.is_some() {
            self.kept = unfinished;
        }
    }

    /// Tells it where the cursor is in the window, to show suggestions next to it.
    pub fn set_area(&mut self, window: &Window, area: Rect) {
        if self.field.is_some() && self.area.replace(area) != Some(area) {
            window.set_ime_cursor_area(
                LogicalPosition::new(area.x0, area.y0),
                LogicalSize::new(area.width(), area.height()),
            );
        }
    }

    /// Has to be called when it was turned on, and knows nothing yet.
    pub fn forget_area(&mut self) {
        self.area = None;
    }

    /// Has to be called when the user types something else.
    pub fn forget_kept(&mut self) {
        self.kept = None;
    }

    /// Whether a finished text is the one that was kept. Some input methods finish it
    /// themselves when they have to stop, and it would be there twice.
    pub fn is_kept(&mut self, text: &str) -> bool {
        self.kept.take().as_deref() == Some(text)
    }
}
