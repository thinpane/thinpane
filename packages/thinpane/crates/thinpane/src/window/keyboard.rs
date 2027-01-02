//! What happens when a key is pressed.

use std::time::Instant;

use kurbo::Vec2;
use thinpane_native::{Key as InputKey, KeyUse};
use thinpane_runtime::{KeyPress, Modifiers};
use winit::{
    event::{ElementState, KeyEvent},
    keyboard::{Key, NamedKey},
};

use super::{OpenWindow, scrolling::SCROLL_STEP};
use crate::{
    keys::{self, Edit},
    shortcuts::{self, Press},
    tree::KeyScroll,
};

impl OpenWindow {
    pub(super) fn press_key(&mut self, event: &KeyEvent) {
        if let Some(menu) = &mut self.menu {
            // The app doesn't hear of its release either.
            self.shortcut_keys.insert(event.physical_key, None);
            let pressed = menu.press_key(&event.logical_key);
            self.use_menu(pressed);
            return;
        }
        self.input_method.forget_kept();
        let press = self.press_of(event);
        let has_field = self.tree.focused_field().is_some();
        let edit = (has_field || self.tree.has_selection())
            .then(|| Edit::from_key(&press, event.text.as_deref()))
            .flatten();
        // It gets all keys.
        let has_input = self.tree.focused_input().is_some();
        if !has_input && self.close_modal(event) {
            return;
        }
        let Modifiers {
            ctrl, alt, meta, ..
        } = press.modifiers;
        let is_for_field = has_field && edit.is_some() && !ctrl && !alt && !meta;
        if self.press_shortcut(event, &press, has_input || is_for_field) {
            return;
        }
        self.report_key(event);
        if has_input {
            // Other shortcuts get what it has no use for.
            if self.press_input_key(event) || self.press_shortcut(event, &press, false) {
                return;
            }
        }
        if let Some(edit) = edit
            && self.edit_text(&edit, event.repeat)
        {
            self.report_text();
            return;
        }
        let Modifiers {
            ctrl,
            shift,
            alt,
            meta,
        } = self.pointer.modifiers();
        // With those, a key means something else.
        if ctrl || alt || meta {
            return;
        }
        let focused = self.tree.focused();
        match (event.logical_key.as_ref(), focused) {
            (Key::Named(NamedKey::Tab), _) => {
                let root = self.root();
                self.tree.order(|| self.runtime.reading_order(root));
                self.tree.move_focus(shift);
                self.report_text();
            }
            (Key::Named(NamedKey::ContextMenu), _) => self.open_menu_at_cursor(),
            (Key::Named(NamedKey::F10), _) if shift => self.open_menu_at_cursor(),
            (Key::Named(NamedKey::Enter) | Key::Character(" "), Some(tag))
                if self.tree.focused_field().is_none() =>
            {
                if !event.repeat {
                    self.runtime.press(tag);
                }
            }
            (key, _) => {
                if let Some(scroll) = key_scroll(key, shift)
                    && self.tree.scroll_with_key(scroll, Instant::now())
                {
                    self.window.request_redraw();
                }
            }
        }
    }

    /// Asks the app to close the modal in front if the key does that. Returns whether it
    /// does.
    fn close_modal(&self, event: &KeyEvent) -> bool {
        let is_escape = event.logical_key == Key::Named(NamedKey::Escape)
            && self.pointer.modifiers() == Modifiers::default();
        let Some(modal) = self.tree.front_modal().filter(|_| is_escape) else {
            return false;
        };
        self.report_key(event);
        if !event.repeat {
            self.runtime.request_close(modal);
        }
        true
    }

    /// Runs the shortcut of a key. While it's held, only that one can run again, so the key
    /// doesn't do something else once that shortcut is gone. Returns whether the key belongs
    /// to a shortcut.
    fn press_shortcut(&mut self, event: &KeyEvent, press: &Press, is_for_text: bool) -> bool {
        let shortcuts = self.shortcuts.lock().unwrap();
        if event.repeat {
            let Some(&held) = self.shortcut_keys.get(&event.physical_key) else {
                return false;
            };
            if let Some(id) = held
                && let Some(shortcut) = shortcuts.get(&(self.root(), id))
                && shortcut.options.repeats
                && shortcut.matches(press)
            {
                self.runtime.shortcut(id);
            }
            return true;
        }
        let shortcut = shortcuts::find(&shortcuts, self.root(), press, is_for_text);
        if let Some(id) = shortcut {
            self.shortcut_keys.insert(event.physical_key, shortcut);
            self.runtime.shortcut(id);
        }
        shortcut.is_some()
    }

    pub(super) fn release_key(&mut self, event: &KeyEvent) {
        if self.shortcut_keys.remove(&event.physical_key).is_none() {
            self.report_key(event);
            self.tree.release_input_key(&self.input_key(event));
        }
    }

    /// Returns whether the component's view with the focus has a use for the key.
    fn press_input_key(&mut self, event: &KeyEvent) -> bool {
        let edit = match self.tree.press_input_key(&self.input_key(event)) {
            KeyUse::None => return false,
            KeyUse::Used => return true,
            KeyUse::Copy => Edit::Copy,
            KeyUse::Paste => Edit::Paste,
        };
        self.edit_text(&edit, event.repeat)
    }

    fn press_of<'a>(&self, event: &'a KeyEvent) -> Press<'a> {
        Press {
            logical: &event.logical_key,
            unmodified: &event.key_without_modifiers,
            physical: event.physical_key,
            modifiers: self.pointer.modifiers(),
        }
    }

    fn input_key(&self, event: &KeyEvent) -> InputKey {
        let unmodified = match &event.key_without_modifiers {
            Key::Character(text) => text.chars().next(),
            _ => None,
        };
        InputKey {
            key: keys::key(&event.logical_key),
            code: keys::code(event.physical_key),
            text: event.text.as_deref().map(str::to_owned),
            unmodified,
            shortcut: self.press_of(event).letter(),
            modifiers: self.input_modifiers(),
            is_repeated: event.repeat,
        }
    }

    /// Tells the view that has the focus.
    fn report_key(&self, event: &KeyEvent) {
        if let Some(tag) = self.tree.focused() {
            let key = KeyPress {
                is_down: event.state == ElementState::Pressed,
                key: keys::key(&event.logical_key),
                code: keys::code(event.physical_key),
                modifiers: self.pointer.modifiers(),
                is_repeated: event.repeat,
            };
            self.runtime.key(tag, &key);
        }
    }
}

/// How a key scrolls, if it does.
fn key_scroll(key: Key<&str>, shift: bool) -> Option<KeyScroll> {
    let by = |x, y| KeyScroll::By(Vec2::new(x, y) * SCROLL_STEP);
    let Key::Named(key) = key else {
        return (key == Key::Character(" ")).then_some(KeyScroll::Page {
            is_backwards: shift,
        });
    };
    Some(match key {
        NamedKey::ArrowUp => by(0.0, -1.0),
        NamedKey::ArrowDown => by(0.0, 1.0),
        NamedKey::ArrowLeft => by(-1.0, 0.0),
        NamedKey::ArrowRight => by(1.0, 0.0),
        NamedKey::PageUp => KeyScroll::Page { is_backwards: true },
        NamedKey::PageDown => KeyScroll::Page {
            is_backwards: false,
        },
        NamedKey::Home => KeyScroll::All { is_backwards: true },
        NamedKey::End => KeyScroll::All {
            is_backwards: false,
        },
        _ => return None,
    })
}
