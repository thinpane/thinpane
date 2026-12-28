//! What happens when a key is pressed.

use std::time::Instant;

use kurbo::Vec2;
use runtime::{KeyPress, Modifiers};
use winit::{
    event::{ElementState, KeyEvent},
    keyboard::{Key, NamedKey},
    platform::modifier_supplement::KeyEventExtModifierSupplement,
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
            self.shortcut_keys.insert(event.physical_key);
            if let Key::Named(key) = event.logical_key {
                let pressed = menu.press_key(key);
                self.use_menu(pressed);
            }
            return;
        }
        self.input_method.forget_kept();
        let press = Press {
            logical: &event.logical_key,
            unmodified: &event.key_without_modifiers(),
            physical: event.physical_key,
            modifiers: self.pointer.modifiers(),
        };
        let has_field = self.tree.focused_field().is_some();
        let edit = (has_field || self.tree.has_selection())
            .then(|| Edit::from_key(&press, event.text.as_deref()))
            .flatten();
        if self.close_modal(event) {
            return;
        }
        if self.press_shortcut(event, &press, has_field && edit.is_some()) {
            return;
        }
        self.report_key(event);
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
        let Key::Named(key) = event.logical_key else {
            return;
        };
        let focused = self.tree.focused();
        match (key, focused) {
            (NamedKey::Tab, _) => {
                self.tree.move_focus(shift);
                self.report_text();
            }
            (NamedKey::ContextMenu, _) => self.open_menu_at_cursor(),
            (NamedKey::F10, _) if shift => self.open_menu_at_cursor(),
            (NamedKey::Enter | NamedKey::Space, Some(tag))
                if self.tree.focused_field().is_none() =>
            {
                if !event.repeat {
                    self.runtime.press(tag);
                }
            }
            _ => {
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

    /// Returns whether the key belongs to a shortcut, which then ran if it wasn't held
    /// already. While typing, keys without Ctrl and the like belong to the text.
    fn press_shortcut(&mut self, event: &KeyEvent, press: &Press, is_typing: bool) -> bool {
        if event.repeat {
            return self.shortcut_keys.contains(&event.physical_key);
        }
        let Modifiers {
            ctrl, alt, meta, ..
        } = press.modifiers;
        if is_typing && !ctrl && !alt && !meta {
            return false;
        }
        let shortcut = shortcuts::find(&self.shortcuts.lock().unwrap(), self.root(), press);
        if let Some(id) = shortcut {
            self.shortcut_keys.insert(event.physical_key);
            self.runtime.shortcut(id);
        }
        shortcut.is_some()
    }

    pub(super) fn release_key(&mut self, event: &KeyEvent) {
        if !self.shortcut_keys.remove(&event.physical_key) {
            self.report_key(event);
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
fn key_scroll(key: NamedKey, shift: bool) -> Option<KeyScroll> {
    let by = |x, y| KeyScroll::By(Vec2::new(x, y) * SCROLL_STEP);
    Some(match key {
        NamedKey::ArrowUp => by(0.0, -1.0),
        NamedKey::ArrowDown => by(0.0, 1.0),
        NamedKey::ArrowLeft => by(-1.0, 0.0),
        NamedKey::ArrowRight => by(1.0, 0.0),
        NamedKey::PageUp => KeyScroll::Page { is_backwards: true },
        NamedKey::PageDown => KeyScroll::Page {
            is_backwards: false,
        },
        NamedKey::Space => KeyScroll::Page {
            is_backwards: shift,
        },
        NamedKey::Home => KeyScroll::All { is_backwards: true },
        NamedKey::End => KeyScroll::All {
            is_backwards: false,
        },
        _ => return None,
    })
}
