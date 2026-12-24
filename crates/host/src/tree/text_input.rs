//! What `TextInput`s do with the keyboard and the mouse.

use std::ops::Range;

use kurbo::{Affine, Point, Rect};
use runtime::{MountOperation, TextInputEvent};
use text::Unit;

use super::{Target, ViewTree, placement};
use crate::{
    input_method::Field,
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

    /// The same, for the input method.
    pub fn typing_field(&self) -> Option<Field> {
        let tag = self.focused_field()?;
        let field = self.views.get(&tag)?.input.as_ref()?;
        Some(Field {
            tag,
            is_secret: field.is_secret(),
        })
    }

    /// Shows what an input method types in the focused `TextInput`, until it's finished.
    pub fn compose(&mut self, text: String, cursor: Option<Range<usize>>) {
        if let Some(tag) = self.focused_field()
            && let Some(field) = self.field_mut(tag)
        {
            field.compose(text, cursor);
            self.show_field_cursor(tag);
        }
    }

    /// Types what an input method finished.
    pub fn commit(&mut self, text: &str) {
        if let Some(tag) = self.focused_field()
            && let Some(field) = self.field_mut(tag)
        {
            field.commit(text);
            self.show_field_cursor(tag);
        }
    }

    /// Types what an input method hasn't finished, because the user does something else.
    pub fn interrupt_composing(&mut self) {
        if let Some(tag) = self.focused_field()
            && let Some(field) = self.field_mut(tag)
        {
            field.interrupt();
        }
    }

    /// What was typed like that, since the last call.
    pub fn take_interrupted(&mut self) -> Option<String> {
        let mut fields = self.fields.iter();
        fields.find_map(|tag| self.views.get_mut(tag)?.input.as_mut()?.take_interrupted())
    }

    /// Has to be called before each frame.
    pub fn measure_composition(&mut self) {
        if let Some(tag) = self.focused_field()
            && let Some(field) = self.field_mut(tag)
        {
            field.measure_composition();
        }
    }

    /// Where the text cursor is in the window, unless that's about to change.
    pub fn cursor_area(&self) -> Option<Rect> {
        let mut tag = self.focused_field()?;
        let mut area = self.views.get(&tag)?.input.as_ref()?.cursor_in_view()?;
        while let Some(parent) = self.views[&tag].parent {
            let (_, data) = self.mounted(tag);
            let to_window = Affine::translate(-self.views[&parent].scroll) * placement(data);
            area = to_window.transform_rect_bbox(area);
            tag = parent;
        }
        Some(area)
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
        {
            self.show_field_cursor(tag);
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
        if handled != Handled::No {
            self.show_field_cursor(tag);
        }
        if handled == Handled::Finished {
            self.blur(tag);
        }
        handled != Handled::No
    }

    /// What can be copied from the focused `TextInput`, if something is selected.
    pub fn selected_text(&self) -> Option<&str> {
        let tag = self.focused_field()?;
        self.views.get(&tag)?.input.as_ref()?.selected_text()
    }

    /// Deletes what's selected in the focused `TextInput`, and returns it.
    pub fn cut_from_field(&mut self) -> Option<String> {
        let tag = self.focused_field()?;
        let text = self.field_mut(tag)?.cut()?;
        self.show_field_cursor(tag);
        Some(text)
    }

    /// Does nothing if the `TextInput` hasn't the focus any more.
    pub fn paste_into_field(&mut self, tag: i32, text: &str) {
        if self.focused_field() == Some(tag)
            && let Some(field) = self.field_mut(tag)
        {
            field.paste(text);
            self.show_field_cursor(tag);
        }
    }

    /// Focuses the `TextInput` at a point in the window, if there's one, and pastes there.
    pub fn paste_at(&mut self, position: Point, text: &str) {
        let target = self.hit_test(position);
        if let Some(target) = target.filter(|target| self.fields.contains(&target.tag)) {
            self.focus_pressed(Some(target.tag));
            self.press_field(target, position, Unit::Character, false, true);
            self.paste_into_field(target.tag, text);
        }
    }

    fn show_field_cursor(&mut self, tag: i32) {
        let field = self.field_mut(tag);
        if let Some(cursor) = field.and_then(|field| field.cursor_in_view()) {
            self.scroll_into_view(tag, cursor);
        }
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
