//! What `TextInput`s do with the keyboard and the mouse.

use kurbo::Point;
use runtime::{MountOperation, TextInputEvent};
use text::Unit;

use super::{Target, ViewTree};
use crate::{
    keys::Edit,
    text_input::{Handled, TextField},
};

impl ViewTree {
    fn field_mut(&mut self, tag: i32) -> Option<&mut TextField> {
        self.views.get_mut(&tag)?.input.as_mut()
    }

    /// The `TextInput` that has the focus.
    pub fn focused_field(&self) -> Option<i32> {
        self.focus.view.filter(|tag| self.fields.contains(tag))
    }

    pub(super) fn apply_to_field(&mut self, operation: MountOperation) {
        match operation {
            MountOperation::SetTextInput {
                tag,
                input,
                context,
            } => {
                let field = &mut self.view_mut(tag).input;
                match field {
                    Some(field) => field.set(*input),
                    None => *field = Some(TextField::new(*input, context)),
                }
                self.fields.insert(tag);
            }
            MountOperation::EditText {
                tag,
                event_count,
                text,
                selection,
            } => {
                if let Some(field) = self.field_mut(tag) {
                    field.edit(event_count, text, selection);
                }
            }
            _ => {}
        }
    }

    /// Has to be called after a transaction, which can have the layout that the focused
    /// `TextInput` waits for.
    pub(super) fn follow_cursor(&mut self) {
        if let Some(tag) = self.focused_field()
            && let Some(field) = self.field_mut(tag)
            && field.follow_cursor()
            && let Some(cursor) = field.cursor_in_view()
        {
            self.scroll_into_view(tag, cursor);
        }
    }

    /// Does what a key means in the focused `TextInput`. Returns false without one, or
    /// if it means nothing there.
    pub fn edit_field(&mut self, edit: &Edit, is_repeated: bool) -> bool {
        let Some(tag) = self.focused_field() else {
            return false;
        };
        let Some(field) = self.field_mut(tag) else {
            return false;
        };
        let handled = field.press_key(edit, is_repeated);
        let cursor = field.cursor_in_view();
        if let Some(cursor) = cursor
            && handled != Handled::No
        {
            self.scroll_into_view(tag, cursor);
        }
        if handled == Handled::Finished {
            self.blur(tag);
        }
        handled != Handled::No
    }

    /// Puts the cursor where the mouse was pressed, if that's in a `TextInput` that has
    /// the focus now. `was_focused` says whether it had it already.
    pub fn press_field(
        &mut self,
        target: Target,
        position: Point,
        unit: Unit,
        extend: bool,
        was_focused: bool,
    ) {
        if self.focused_field() == Some(target.tag)
            && let Some(field) = self.field_mut(target.tag)
        {
            let point = target.from_window * position;
            field.press(point, unit, extend, was_focused);
        }
    }

    /// Selects while the mouse is held. Returns whether it was pressed in the focused
    /// `TextInput`.
    pub fn drag_field(&mut self, pressed: Target, position: Point) -> bool {
        let is_focused = self.focused_field() == Some(pressed.tag);
        let field = self.field_mut(pressed.tag).filter(|_| is_focused);
        if let Some(field) = field {
            field.drag(pressed.from_window * position);
        }
        is_focused
    }

    /// What to tell the app about `TextInput`s since the last call.
    pub fn take_field_events(&mut self) -> Vec<(i32, TextInputEvent)> {
        let mut events = Vec::new();
        for tag in &self.fields {
            let field = self.views.get_mut(tag).and_then(|view| view.input.as_mut());
            let new = field.map(TextField::take_events).unwrap_or_default();
            events.extend(new.into_iter().map(|event| (*tag, event)));
        }
        events
    }

    /// Where the cursor is, if there's one. It's different after each change.
    pub fn cursor(&self) -> Option<(i32, i32, usize)> {
        let tag = self.focused_field()?;
        let (count, index) = self.views.get(&tag)?.input.as_ref()?.cursor_state()?;
        Some((tag, count, index))
    }
}
