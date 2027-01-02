//! The keys an app wants to hear of whatever has the focus.

use std::collections::BTreeMap;

use thinpane_runtime::{Modifiers, ShortcutOptions};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

/// By the root views of their windows, and their numbers, which are greater for newer ones.
pub type Shortcuts = BTreeMap<(i32, i32), Shortcut>;

/// A window's newest shortcut for a key, if there's one. A key that belongs to what the user types
/// in is only for shortcuts that ask for it.
pub fn find(shortcuts: &Shortcuts, window: i32, press: &Press, is_for_text: bool) -> Option<i32> {
    let mut newest_first = shortcuts
        .range((window, i32::MIN)..=(window, i32::MAX))
        .rev();
    newest_first
        .find(|(_, shortcut)| {
            (!is_for_text || shortcut.options.while_typing) && shortcut.matches(press)
        })
        .map(|((_, id), _)| *id)
}

/// A key that went down.
pub struct Press<'a> {
    pub logical: &'a Key,
    /// What it would be without any modifiers.
    pub unmodified: &'a Key,
    pub physical: PhysicalKey,
    pub modifiers: Modifiers,
}

#[derive(Debug, PartialEq)]
pub struct Shortcut {
    modifiers: Modifiers,
    key: ShortcutKey,
    pub options: ShortcutOptions,
}

#[derive(Debug, PartialEq)]
enum ShortcutKey {
    Named(NamedKey),
    /// A lowercase letter, a digit or a space.
    Letter(char),
    /// Which modifiers it takes to type it depends on the keyboard.
    Symbol(char),
}

/// Their names are those of the web.
const NAMED: [NamedKey; 26] = [
    NamedKey::ArrowDown,
    NamedKey::ArrowLeft,
    NamedKey::ArrowRight,
    NamedKey::ArrowUp,
    NamedKey::Backspace,
    NamedKey::Delete,
    NamedKey::End,
    NamedKey::Enter,
    NamedKey::Escape,
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
    NamedKey::Home,
    NamedKey::Insert,
    NamedKey::PageDown,
    NamedKey::PageUp,
    NamedKey::Tab,
];

impl Shortcut {
    /// Fails with what's wrong with it.
    pub fn parse(keys: &str) -> Result<Self, String> {
        // The last one can be a plus itself, as in `Mod++`.
        let end = keys.strip_suffix('+').unwrap_or(keys);
        let (held, key) = match end.rfind('+') {
            Some(index) => (Some(&keys[..index]), &keys[index + 1..]),
            None => (None, keys),
        };
        let mut modifiers = Modifiers::default();
        for name in held.into_iter().flat_map(|held| held.split('+')) {
            match name {
                "Mod" if cfg!(target_os = "macos") => modifiers.meta = true,
                "Mod" | "Ctrl" => modifiers.ctrl = true,
                "Alt" => modifiers.alt = true,
                "Shift" => modifiers.shift = true,
                "Meta" => modifiers.meta = true,
                _ => return Err(format!("`{name}` isn't Mod, Ctrl, Alt, Shift or Meta")),
            }
        }
        let key = ShortcutKey::parse(key)?;
        if let ShortcutKey::Symbol(symbol) = key
            && modifiers.shift
        {
            return Err(format!(
                "`{symbol}` can't have Shift, use the character that's typed with it"
            ));
        }
        Ok(Self {
            modifiers,
            key,
            options: ShortcutOptions::default(),
        })
    }

    pub fn matches(&self, press: &Press) -> bool {
        let mut held = press.modifiers;
        let is_key = match self.key {
            ShortcutKey::Named(named) => *press.logical == Key::Named(named),
            ShortcutKey::Letter(letter) => press.types(letter),
            ShortcutKey::Symbol(symbol) => {
                held.shift = false;
                character(press.logical) == Some(symbol)
            }
        };
        is_key && held == self.modifiers
    }
}

impl ShortcutKey {
    fn parse(name: &str) -> Result<Self, String> {
        let mut characters = name.chars();
        if let (Some(character), None) = (characters.next(), characters.next()) {
            if character.is_alphanumeric() {
                return Ok(Self::Letter(lowercase(character)));
            }
            if !character.is_whitespace() && !character.is_control() {
                return Ok(Self::Symbol(character));
            }
        }
        if name == "Space" {
            return Ok(Self::Letter(' '));
        }
        NAMED
            .into_iter()
            .find(|named| format!("{named:?}") == name)
            .map(Self::Named)
            .ok_or_else(|| format!("there's no key called `{name}`"))
    }
}

impl Press<'_> {
    /// Whether it's the key of a letter or digit. If the keyboard can't type those,
    /// like Cyrillic ones for letters and French ones for digits, it's the key that
    /// does on an American one.
    pub fn types(&self, wanted: char) -> bool {
        let typed = character(self.unmodified);
        if typed == Some(wanted) {
            return true;
        }
        if wanted.is_ascii_digit() {
            // Those of the number pad only type them with Num Lock.
            character(self.logical) == Some(wanted)
                || (typed.is_some_and(|typed| !typed.is_ascii_digit())
                    && self.american() == Some(wanted))
        } else {
            typed.is_some_and(|typed| !typed.is_ascii()) && self.american() == Some(wanted)
        }
    }

    /// The letter or digit whose key it is.
    pub fn letter(&self) -> Option<char> {
        ('a'..='z')
            .chain('0'..='9')
            .find(|wanted| self.types(*wanted))
    }

    /// The letter or digit that's there on an American keyboard.
    fn american(&self) -> Option<char> {
        let PhysicalKey::Code(code) = self.physical else {
            return None;
        };
        Some(match code {
            KeyCode::KeyA => 'a',
            KeyCode::KeyB => 'b',
            KeyCode::KeyC => 'c',
            KeyCode::KeyD => 'd',
            KeyCode::KeyE => 'e',
            KeyCode::KeyF => 'f',
            KeyCode::KeyG => 'g',
            KeyCode::KeyH => 'h',
            KeyCode::KeyI => 'i',
            KeyCode::KeyJ => 'j',
            KeyCode::KeyK => 'k',
            KeyCode::KeyL => 'l',
            KeyCode::KeyM => 'm',
            KeyCode::KeyN => 'n',
            KeyCode::KeyO => 'o',
            KeyCode::KeyP => 'p',
            KeyCode::KeyQ => 'q',
            KeyCode::KeyR => 'r',
            KeyCode::KeyS => 's',
            KeyCode::KeyT => 't',
            KeyCode::KeyU => 'u',
            KeyCode::KeyV => 'v',
            KeyCode::KeyW => 'w',
            KeyCode::KeyX => 'x',
            KeyCode::KeyY => 'y',
            KeyCode::KeyZ => 'z',
            KeyCode::Digit0 => '0',
            KeyCode::Digit1 => '1',
            KeyCode::Digit2 => '2',
            KeyCode::Digit3 => '3',
            KeyCode::Digit4 => '4',
            KeyCode::Digit5 => '5',
            KeyCode::Digit6 => '6',
            KeyCode::Digit7 => '7',
            KeyCode::Digit8 => '8',
            KeyCode::Digit9 => '9',
            _ => return None,
        })
    }
}

/// The only character a key types, in lowercase.
fn character(key: &Key) -> Option<char> {
    let Key::Character(text) = key else {
        return None;
    };
    let mut characters = text.chars();
    let character = characters.next()?;
    characters.next().is_none().then(|| lowercase(character))
}

/// Stays the same if it would be several characters.
fn lowercase(character: char) -> char {
    let mut lower = character.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(lower), None) => lower,
        _ => character,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers {
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    };
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..NONE
    };
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
    const CTRL_SHIFT: Modifiers = Modifiers {
        shift: true,
        ..CTRL
    };

    fn typed(text: &str) -> Key {
        Key::Character(text.into())
    }

    #[track_caller]
    fn check(
        keys: &str,
        modifiers: Modifiers,
        (logical, unmodified): (&str, &str),
        code: KeyCode,
        expected: bool,
    ) {
        let press = Press {
            logical: &typed(logical),
            unmodified: &typed(unmodified),
            physical: PhysicalKey::Code(code),
            modifiers,
        };
        let shortcut = Shortcut::parse(keys).unwrap();
        assert_eq!(shortcut.matches(&press), expected, "{keys}");
    }

    #[test]
    fn matches_letters_with_exact_modifiers() {
        for keys in ["Ctrl+K", "Ctrl+k"] {
            check(keys, CTRL, ("k", "k"), KeyCode::KeyK, true);
            // With Caps Lock.
            check(keys, CTRL, ("K", "k"), KeyCode::KeyK, true);
            check(keys, NONE, ("k", "k"), KeyCode::KeyK, false);
            check(keys, CTRL_SHIFT, ("K", "k"), KeyCode::KeyK, false);
        }
        check("Ctrl+Shift+K", CTRL_SHIFT, ("K", "k"), KeyCode::KeyK, true);
        check(
            "Ctrl+Shift+1",
            CTRL_SHIFT,
            ("!", "1"),
            KeyCode::Digit1,
            true,
        );
    }

    #[test]
    fn follows_the_keyboard_layout() {
        // Dvorak has J where an American keyboard has C.
        check("Ctrl+J", CTRL, ("j", "j"), KeyCode::KeyC, true);
        check("Ctrl+C", CTRL, ("j", "j"), KeyCode::KeyC, false);
        // Russian has no K.
        check("Ctrl+K", CTRL, ("л", "л"), KeyCode::KeyK, true);
        check("Ctrl+Л", CTRL, ("л", "л"), KeyCode::KeyK, true);
        // French has digits with Shift only.
        check("Ctrl+1", CTRL, ("&", "&"), KeyCode::Digit1, true);
        check("Ctrl+2", CTRL, ("é", "é"), KeyCode::Digit2, true);
    }

    #[test]
    fn knows_the_letter_of_a_key() {
        for (text, code, expected) in [
            ("j", KeyCode::KeyC, Some('j')),
            ("с", KeyCode::KeyC, Some('c')),
            ("&", KeyCode::Digit1, Some('1')),
            (";", KeyCode::Semicolon, None),
        ] {
            let press = Press {
                logical: &typed(text),
                unmodified: &typed(text),
                physical: PhysicalKey::Code(code),
                modifiers: NONE,
            };
            assert_eq!(press.letter(), expected, "{text}");
        }
    }

    #[test]
    fn matches_symbols_however_they_are_typed() {
        check("?", SHIFT, ("?", "/"), KeyCode::Slash, true);
        check("?", NONE, ("/", "/"), KeyCode::Slash, false);
        check("/", NONE, ("/", "/"), KeyCode::Slash, true);
        // German.
        check("Ctrl+/", CTRL_SHIFT, ("/", "7"), KeyCode::Digit7, true);
        check("Ctrl++", CTRL_SHIFT, ("+", "="), KeyCode::Equal, true);
        check("+", NONE, ("+", "+"), KeyCode::NumpadAdd, true);
        check("?", CTRL_SHIFT, ("?", "/"), KeyCode::Slash, false);
    }

    #[test]
    fn matches_named_keys() {
        let key = Key::Named(NamedKey::Escape);
        let press = |modifiers| Press {
            logical: &key,
            unmodified: &key,
            physical: PhysicalKey::Code(KeyCode::Escape),
            modifiers,
        };
        let escape = Shortcut::parse("Escape").unwrap();
        assert!(escape.matches(&press(NONE)));
        assert!(!escape.matches(&press(CTRL)));
        // Without Num Lock, 1 is End, and with it that's what it is without modifiers.
        let end_key = Key::Named(NamedKey::End);
        let matches = |shortcut: &Shortcut, logical: &Key| {
            shortcut.matches(&Press {
                logical,
                unmodified: &end_key,
                physical: PhysicalKey::Code(KeyCode::Numpad1),
                modifiers: CTRL,
            })
        };
        let one = Shortcut::parse("Ctrl+1").unwrap();
        let end = Shortcut::parse("Ctrl+End").unwrap();
        assert!(matches(&one, &typed("1")));
        assert!(!matches(&end, &typed("1")));
        assert!(matches(&end, &end_key));
        assert!(!matches(&one, &end_key));
    }

    #[test]
    fn finds_the_newest_of_a_window() {
        let shortcut = |keys| Shortcut::parse(keys).unwrap();
        let shortcuts = Shortcuts::from([
            ((1, 1), shortcut("Escape")),
            ((1, 3), shortcut("Escape")),
            ((1, 4), shortcut("Ctrl+Escape")),
            ((21, 5), shortcut("Escape")),
        ]);
        let escape = Key::Named(NamedKey::Escape);
        let mut press = Press {
            logical: &escape,
            unmodified: &escape,
            physical: PhysicalKey::Code(KeyCode::Escape),
            modifiers: NONE,
        };
        assert_eq!(find(&shortcuts, 1, &press, false), Some(3));
        assert_eq!(find(&shortcuts, 21, &press, false), Some(5));
        press.modifiers = CTRL;
        assert_eq!(find(&shortcuts, 1, &press, false), Some(4));
        press.modifiers = SHIFT;
        assert_eq!(find(&shortcuts, 1, &press, false), None);
    }

    #[test]
    fn leaves_keys_to_the_text() {
        let shortcut = |keys, while_typing| Shortcut {
            options: ShortcutOptions {
                while_typing,
                repeats: false,
            },
            ..Shortcut::parse(keys).unwrap()
        };
        let shortcuts = Shortcuts::from([
            ((1, 1), shortcut("ArrowDown", true)),
            ((1, 2), shortcut("ArrowDown", false)),
            ((1, 3), shortcut("Shift+ArrowDown", false)),
            ((1, 4), shortcut("Ctrl+ArrowDown", false)),
        ]);
        let down = Key::Named(NamedKey::ArrowDown);
        let found = |modifiers, is_for_text| {
            let press = Press {
                logical: &down,
                unmodified: &down,
                physical: PhysicalKey::Code(KeyCode::ArrowDown),
                modifiers,
            };
            find(&shortcuts, 1, &press, is_for_text)
        };
        assert_eq!(found(NONE, false), Some(2));
        assert_eq!(found(NONE, true), Some(1));
        assert_eq!(found(SHIFT, false), Some(3));
        assert_eq!(found(SHIFT, true), None);
        assert_eq!(found(CTRL, false), Some(4));
    }

    #[test]
    fn says_what_is_wrong() {
        for (keys, reason) in [
            ("Ctl+K", "`Ctl` isn't Mod, Ctrl, Alt, Shift or Meta"),
            ("+K", "`` isn't Mod, Ctrl, Alt, Shift or Meta"),
            ("Esc", "there's no key called `Esc`"),
            ("Mod+", "there's no key called `Mod+`"),
            ("Mod", "there's no key called `Mod`"),
            ("", "there's no key called ``"),
            (" ", "there's no key called ` `"),
            (
                "Shift+/",
                "`/` can't have Shift, use the character that's typed with it",
            ),
        ] {
            assert_eq!(Shortcut::parse(keys), Err(reason.to_owned()), "{keys}");
        }
    }
}
