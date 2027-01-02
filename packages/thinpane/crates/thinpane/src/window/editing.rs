//! Selecting and changing text, with the mouse, keys and input methods.

#[cfg(target_os = "linux")]
use std::thread;
use std::time::Instant;

use kurbo::Point;
use thinpane_runtime::Paste;
use thinpane_text::Unit;
use winit::event::Ime;

use super::{OpenWindow, title_bar::TitleBarPress};
#[cfg(target_os = "linux")]
use crate::settings;
use crate::{
    clipboard::{Board, Request},
    delegate::{Place, Wake},
    keys::Edit,
    paste,
    tree::Target,
};

impl OpenWindow {
    /// Puts the focus and the text cursor where the main button was pressed.
    pub(super) fn press_text(&mut self) {
        if let Some(position) = self.pointer.position() {
            self.press_text_at(self.pointer.pressed(), position, self.pointer.clicks());
        }
    }

    /// The same for the last of a number of clicks or taps on a view.
    pub(super) fn press_text_at(&mut self, pressed: Option<Target>, position: Point, clicks: u32) {
        if self.tree.focused_input() == pressed.map(|target| target.tag) && pressed.is_some() {
            self.report_text();
            return;
        }
        let before = self.tree.focused_field();
        self.tree.focus_pressed(pressed.map(|target| target.tag));
        let unit = match clicks % 3 {
            1 => Unit::Character,
            2 => Unit::Word,
            _ => Unit::Paragraph,
        };
        let extend = self.pointer.modifiers().shift;
        self.tree.press_selection(pressed, position, unit, extend);
        if let Some(target) = pressed {
            let was_focused = before == Some(target.tag);
            self.tree
                .press_field(target, position, unit, extend, was_focused);
        }
        self.report_text();
    }

    pub(super) fn drag_text(&mut self) {
        let (Some(target), Some(position)) = (self.pointer.pressed(), self.pointer.position())
        else {
            return;
        };
        if self.tree.is_selecting(target.tag) {
            // Next to text, what's pressed can be something to drag.
            let is_dragged = self.title_bar_press == TitleBarPress::Held
                || self.runtime.scroll_blocker().is_some();
            if is_dragged && !self.tree.is_text_pressed(target.tag) {
                return;
            }
            if self.pointer.select_text(&self.runtime) {
                let size = self.size();
                self.tree.drag_selection(position, size);
                self.window.request_redraw();
            }
        } else if self.tree.drag_field(target.tag, position) {
            self.report_editing();
            self.window.request_redraw();
        }
    }

    /// Scrolls while the mouse is held past the edge of what it selects. Has to be called for
    /// each frame. Returns whether another one is needed.
    pub(super) fn scroll_selection(&mut self, now: Instant) -> bool {
        let (position, size) = (self.pointer.position(), self.size());
        let scrolls = self.pointer.is_selecting()
            && position.is_some_and(|position| self.tree.scroll_selection(position, size, now));
        if scrolls {
            self.drag_text();
        }
        scrolls
    }

    /// Returns whether the key means something in the focused `TextInput`, or else for the
    /// text that's selected.
    pub(super) fn edit_text(&mut self, edit: &Edit, is_repeated: bool) -> bool {
        let copied = match edit {
            Edit::Cut => self.tree.cut_from_field(),
            Edit::Copy => {
                self.copy(Board::Clipboard);
                None
            }
            Edit::Paste => {
                if let Some(tag) = self.tree.focused_text() {
                    self.paste_copied(tag);
                }
                None
            }
            Edit::SelectAll if self.tree.select_all_in_input() => {
                self.share_selection();
                return true;
            }
            _ => {
                let is_handled =
                    self.tree.edit_field(edit, is_repeated) || self.tree.select_with_key(edit);
                if edit.selects() {
                    self.share_selection();
                }
                return is_handled;
            }
        };
        if let Some(text) = copied {
            self.write(Board::Clipboard, text);
        }
        true
    }

    fn write(&self, board: Board, text: String) {
        self.proxy.send(Wake::Clipboard(Request::copy(board, text)));
    }

    fn paste_copied(&self, tag: i32) {
        let place = Place::Field(tag);
        let types = self.tree.paste_types(tag).unwrap_or_default();
        if types.is_empty() {
            self.proxy.send(self.paste_from(Board::Clipboard, place));
            return;
        }
        let (root, types, blobs) = (self.root(), types.to_owned(), self.runtime.blobs().clone());
        let proxy = self.proxy.clone();
        self.reading.run(move || {
            proxy.send(Wake::Paste(root, place, paste::read(&types, &blobs)));
        });
    }

    /// Pastes what's selected, in this app or another, if the desktop wants that.
    #[cfg(target_os = "linux")]
    pub(super) fn paste_selection(&self, place: Place) {
        let (paste, proxy) = (self.paste_from(Board::Selection, place), self.proxy.clone());
        // The desktop may take a while to say it.
        thread::spawn(move || {
            if settings::pastes_selection() {
                proxy.send(paste);
            }
        });
    }

    /// Asks for the text, which comes with [`Wake::Paste`].
    fn paste_from(&self, board: Board, place: Place) -> Wake {
        let (root, proxy) = (self.root(), self.proxy.clone());
        Wake::Clipboard(Request::paste(board, move |text| {
            // Apps are told of a paste in a field even if there's no text.
            if !text.is_empty() || matches!(place, Place::Field(_)) {
                let paste = Paste {
                    text,
                    ..Paste::default()
                };
                proxy.send(Wake::Paste(root, place, paste));
            }
        }))
    }

    /// Lets the middle mouse button paste what's selected.
    pub(super) fn share_selection(&self) {
        if cfg!(target_os = "linux") {
            self.copy(Board::Selection);
        }
    }

    fn copy(&self, board: Board) {
        if let Some((list, rows)) = self.tree.selected_rows() {
            self.runtime
                .copy_rows(list, &rows, board == Board::Selection);
        } else if let Some(text) = self.tree.selected_text() {
            self.write(board, text);
        }
    }

    pub(super) fn handle_input_method(&mut self, event: Ime) {
        match event {
            Ime::Enabled => {
                self.input_method.forget_area();
                self.window.request_redraw();
                return;
            }
            Ime::Preedit(text, cursor) => {
                if !text.is_empty() {
                    self.input_method.forget_kept();
                }
                let cursor = cursor.map(|(start, end)| start.min(end)..start.max(end));
                self.tree.compose(text, cursor);
            }
            Ime::Commit(text) => {
                if !self.input_method.is_kept(&text) {
                    self.tree.commit(&text);
                }
            }
            // It isn't told what's there, which it has to know for that.
            Ime::DeleteSurrounding { .. } => return,
            // The window may have lost the keyboard.
            Ime::Disabled => self.tree.interrupt_composing(),
        }
        self.report_text();
    }

    /// Has to be called after the focus may have changed.
    pub(super) fn update_input_method(&mut self) {
        let unfinished = self.tree.take_interrupted();
        let field = self.tree.typing_field().filter(|_| self.menu.is_none());
        self.input_method
            .set_field(&*self.window, field, unfinished);
    }

    /// Has to be called after a `TextInput` or the focus may have changed.
    pub(super) fn report_text(&mut self) {
        self.report_editing();
        self.report_focus();
        self.update_input_method();
        self.window.request_redraw();
    }

    /// Has to come before the focus is reported, as a field ends with that.
    pub(super) fn report_editing(&mut self) {
        for (tag, event) in self.tree.take_field_events() {
            self.runtime.text_input(tag, &event);
        }
    }

    pub(super) fn report_focus(&mut self) {
        if let Some((lost, got)) = self.tree.take_focus_change() {
            if let Some(tag) = lost {
                self.runtime.focus_changed(tag, false);
            }
            if let Some(tag) = got {
                self.runtime.focus_changed(tag, true);
            }
        }
    }
}
