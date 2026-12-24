//! What keys are called, and what they do in text.

use runtime::Modifiers;
use text::{Deletion, Motion};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use crate::shortcuts::Press;

const IS_MAC: bool = cfg!(target_os = "macos");

/// What a key does in a `TextInput`.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Type(String),
    Enter {
        shift: bool,
    },
    Delete(Deletion),
    Move {
        motion: Motion,
        extend: bool,
    },
    /// By as much as is shown.
    Page {
        is_backwards: bool,
        extend: bool,
    },
    SelectAll,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
}

impl Edit {
    /// `text` is what the key types.
    pub fn from_key(press: &Press, text: Option<&str>) -> Option<Self> {
        let Modifiers {
            ctrl,
            shift,
            alt,
            meta,
        } = press.modifiers;
        // macOS has keys of its own to move by words and to the ends.
        let (by_word, to_end, others) = if IS_MAC {
            (alt, meta, ctrl)
        } else {
            (ctrl, ctrl, alt || meta)
        };
        if others {
            return None;
        }
        let is_plain = !by_word && !to_end;
        let motion = |motion| Self::Move {
            motion,
            extend: shift,
        };
        let page = |is_backwards| Self::Page {
            is_backwards,
            extend: shift,
        };
        let types = !to_end && (is_plain || IS_MAC);
        // macOS has them only with its own modifier.
        let types_with_mod = |letter| to_end && press.types(letter);
        let is_old = |key, is_held: bool| !IS_MAC && *press.logical == Key::Named(key) && is_held;
        Some(match press.logical {
            Key::Named(NamedKey::Cut) => Self::Cut,
            Key::Named(NamedKey::Copy) => Self::Copy,
            Key::Named(NamedKey::Paste) => Self::Paste,
            Key::Named(NamedKey::Undo) => Self::Undo,
            Key::Named(NamedKey::Redo) => Self::Redo,
            // What these did before Ctrl+X, Ctrl+C and Ctrl+V.
            _ if is_old(NamedKey::Delete, shift && !ctrl) => Self::Cut,
            _ if is_old(NamedKey::Insert, ctrl && !shift) => Self::Copy,
            _ if is_old(NamedKey::Insert, shift && !ctrl) => Self::Paste,
            Key::Named(NamedKey::Enter) if is_plain => Self::Enter { shift },
            Key::Named(NamedKey::Backspace) if by_word => Self::Delete(Deletion::WordBackward),
            Key::Named(NamedKey::Backspace) if is_plain => Self::Delete(Deletion::Backward),
            Key::Named(NamedKey::Delete) if by_word && !shift => {
                Self::Delete(Deletion::WordForward)
            }
            Key::Named(NamedKey::Delete) if is_plain && !shift => Self::Delete(Deletion::Forward),
            Key::Named(NamedKey::ArrowLeft) if by_word => motion(Motion::WordLeft),
            Key::Named(NamedKey::ArrowRight) if by_word => motion(Motion::WordRight),
            Key::Named(NamedKey::ArrowLeft) if to_end => motion(Motion::LineStart),
            Key::Named(NamedKey::ArrowRight) if to_end => motion(Motion::LineEnd),
            Key::Named(NamedKey::ArrowUp) if IS_MAC && to_end => motion(Motion::Start),
            Key::Named(NamedKey::ArrowDown) if IS_MAC && to_end => motion(Motion::End),
            Key::Named(NamedKey::Home) if to_end => motion(Motion::Start),
            Key::Named(NamedKey::End) if to_end => motion(Motion::End),
            Key::Named(NamedKey::ArrowLeft) => motion(Motion::Left),
            Key::Named(NamedKey::ArrowRight) => motion(Motion::Right),
            Key::Named(NamedKey::ArrowUp) if is_plain => motion(Motion::Up),
            Key::Named(NamedKey::ArrowDown) if is_plain => motion(Motion::Down),
            Key::Named(NamedKey::Home) => motion(Motion::LineStart),
            Key::Named(NamedKey::End) => motion(Motion::LineEnd),
            Key::Named(NamedKey::PageUp) if is_plain => page(true),
            Key::Named(NamedKey::PageDown) if is_plain => page(false),
            Key::Character(_) if types_with_mod('a') && !shift => Self::SelectAll,
            Key::Character(_) if types_with_mod('x') && !shift => Self::Cut,
            Key::Character(_) if types_with_mod('c') && !shift => Self::Copy,
            // With Shift other apps paste only the text, which is all there is here.
            Key::Character(_) if types_with_mod('v') => Self::Paste,
            Key::Character(_) if types_with_mod('z') && shift => Self::Redo,
            Key::Character(_) if types_with_mod('z') => Self::Undo,
            Key::Character(_) if types_with_mod('y') && !shift && !IS_MAC => Self::Redo,
            Key::Character(_) | Key::Named(NamedKey::Space) if types => Self::Type(text?.into()),
            _ => return None,
        })
    }

    /// Whether it changes what's selected and leaves the text.
    pub fn selects(&self) -> bool {
        matches!(
            self,
            Self::SelectAll | Self::Move { extend: true, .. } | Self::Page { extend: true, .. }
        )
    }
}

// The names are the web's, which React Native uses too.

/// What a key types, or its name.
pub fn key(key: &Key) -> String {
    match key {
        Key::Character(text) => text.to_string(),
        Key::Named(NamedKey::Space) => " ".to_owned(),
        Key::Named(NamedKey::Super) => "Meta".to_owned(),
        // The rest have the web's names.
        Key::Named(named) => format!("{named:?}"),
        Key::Dead(_) => "Dead".to_owned(),
        Key::Unidentified(_) => "Unidentified".to_owned(),
    }
}

/// Where a key is, as the name of the one that's there on an American keyboard.
pub fn code(key: PhysicalKey) -> String {
    match key {
        PhysicalKey::Code(KeyCode::SuperLeft) => "MetaLeft".to_owned(),
        PhysicalKey::Code(KeyCode::SuperRight) => "MetaRight".to_owned(),
        PhysicalKey::Code(code) => format!("{code:?}"),
        PhysicalKey::Unidentified(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use winit::keyboard::NativeKeyCode;

    use super::*;

    fn edit(logical: &Key, modifiers: Modifiers, text: Option<&str>) -> Option<Edit> {
        let press = Press {
            logical,
            unmodified: logical,
            physical: PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            modifiers,
        };
        Edit::from_key(&press, text)
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn edits_text() {
        let none = Modifiers::default();
        let ctrl = Modifiers { ctrl: true, ..none };
        let shift = Modifiers {
            shift: true,
            ..none
        };
        let alt = Modifiers { alt: true, ..none };
        let a = Key::Character("a".into());
        let motion = |motion, extend| Some(Edit::Move { motion, extend });

        assert_eq!(edit(&a, none, Some("a")), Some(Edit::Type("a".into())));
        assert_eq!(edit(&a, ctrl, Some("a")), Some(Edit::SelectAll));
        assert_eq!(edit(&a, alt, Some("a")), None);
        assert_eq!(edit(&Key::Character("b".into()), ctrl, Some("b")), None);
        let space = Key::Named(NamedKey::Space);
        assert_eq!(edit(&space, none, Some(" ")), Some(Edit::Type(" ".into())));

        let ctrl_shift = Modifiers {
            shift: true,
            ..ctrl
        };
        let letter = |letter: &str| Key::Character(letter.into());
        let (delete, insert) = (Key::Named(NamedKey::Delete), Key::Named(NamedKey::Insert));
        for (key, modifiers, expected) in [
            (letter("x"), ctrl, Some(Edit::Cut)),
            (letter("c"), ctrl, Some(Edit::Copy)),
            (letter("v"), ctrl, Some(Edit::Paste)),
            (letter("z"), ctrl, Some(Edit::Undo)),
            (letter("z"), ctrl_shift, Some(Edit::Redo)),
            (letter("y"), ctrl, Some(Edit::Redo)),
            (letter("c"), ctrl_shift, None),
            (delete.clone(), shift, Some(Edit::Cut)),
            (delete.clone(), none, Some(Edit::Delete(Deletion::Forward))),
            (delete, ctrl_shift, None),
            (insert.clone(), ctrl, Some(Edit::Copy)),
            (insert.clone(), shift, Some(Edit::Paste)),
            (insert, none, None),
        ] {
            assert_eq!(edit(&key, modifiers, None), expected, "{key:?}");
        }

        let left = Key::Named(NamedKey::ArrowLeft);
        assert_eq!(edit(&left, none, None), motion(Motion::Left, false));
        assert_eq!(edit(&left, shift, None), motion(Motion::Left, true));
        assert_eq!(edit(&left, ctrl, None), motion(Motion::WordLeft, false));
        let home = Key::Named(NamedKey::Home);
        assert_eq!(edit(&home, none, None), motion(Motion::LineStart, false));
        assert_eq!(edit(&home, ctrl, None), motion(Motion::Start, false));
        assert_eq!(edit(&Key::Named(NamedKey::Tab), none, Some("\t")), None);
        assert_eq!(edit(&Key::Named(NamedKey::Escape), none, None), None);
    }

    #[test]
    fn uses_the_names_of_the_web() {
        assert_eq!(key(&Key::Character("K".into())), "K");
        assert_eq!(key(&Key::Named(NamedKey::Space)), " ");
        assert_eq!(key(&Key::Named(NamedKey::ArrowUp)), "ArrowUp");
        assert_eq!(key(&Key::Named(NamedKey::Super)), "Meta");
        assert_eq!(code(PhysicalKey::Code(KeyCode::KeyK)), "KeyK");
        assert_eq!(code(PhysicalKey::Code(KeyCode::Digit1)), "Digit1");
        assert_eq!(code(PhysicalKey::Code(KeyCode::SuperLeft)), "MetaLeft");
    }
}
