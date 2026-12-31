//! The system's input method, which types what the keyboard has no keys for: other
//! writing systems, accents and emoji.

use kurbo::Rect;
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    window::{
        ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData, Window,
    },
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
    pub fn set_field(
        &mut self,
        window: &dyn Window,
        field: Option<Field>,
        unfinished: Option<String>,
    ) {
        if self.field == field && unfinished.is_none() {
            return;
        }
        if self.field.is_some() {
            request(window, ImeRequest::Disable);
        }
        if let Some(field) = field {
            let purpose = if field.is_secret {
                ImePurpose::Password
            } else {
                ImePurpose::Normal
            };
            let capabilities = ImeCapabilities::new()
                .with_hint_and_purpose()
                .with_cursor_area();
            // Where the cursor is follows.
            let data = at(Rect::ZERO).with_hint_and_purpose(ImeHint::NONE, purpose);
            let start = ImeEnableRequest::new(capabilities, data);
            let start = start.expect("the data is for what it can do");
            request(window, ImeRequest::Enable(start));
        }
        self.field = field;
        self.area = None;
        if unfinished.is_some() {
            self.kept = unfinished;
        }
    }

    /// Tells it where the cursor is in the window, to show suggestions next to it.
    pub fn set_area(&mut self, window: &dyn Window, area: Rect) {
        if self.field.is_some() && self.area.replace(area) != Some(area) {
            request(window, ImeRequest::Update(at(area)));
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

fn at(area: Rect) -> ImeRequestData {
    ImeRequestData::default().with_cursor_area(
        LogicalPosition::new(area.x0, area.y0).into(),
        LogicalSize::new(area.width(), area.height()).into(),
    )
}

fn request(window: &dyn Window, request: ImeRequest) {
    if let Err(error) = window.request_ime_update(request) {
        eprintln!("warning: failed to use the input method: {error}");
    }
}
