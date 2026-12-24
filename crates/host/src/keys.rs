//! The names the web has for keys, which React Native uses too.

use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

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
    use super::*;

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
