//! The keys of a keyboard.

macro_rules! keys {
    ($($key:ident $name:literal $code:literal,)*) => {
        /// A key by its place on an American keyboard, with the code Linux gives it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Key {
            $($key = $code,)*
        }

        impl Key {
            /// By its name in scripts, like `enter` or `a`.
            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$key),)*
                    _ => None,
                }
            }
        }
    };
}

keys! {
    Escape "escape" 1,
    One "1" 2,
    Two "2" 3,
    Three "3" 4,
    Four "4" 5,
    Five "5" 6,
    Six "6" 7,
    Seven "7" 8,
    Eight "8" 9,
    Nine "9" 10,
    Zero "0" 11,
    Minus "-" 12,
    Equal "=" 13,
    Backspace "backspace" 14,
    Tab "tab" 15,
    Q "q" 16,
    W "w" 17,
    E "e" 18,
    R "r" 19,
    T "t" 20,
    Y "y" 21,
    U "u" 22,
    I "i" 23,
    O "o" 24,
    P "p" 25,
    LeftBracket "[" 26,
    RightBracket "]" 27,
    Enter "enter" 28,
    Ctrl "ctrl" 29,
    A "a" 30,
    S "s" 31,
    D "d" 32,
    F "f" 33,
    G "g" 34,
    H "h" 35,
    J "j" 36,
    K "k" 37,
    L "l" 38,
    Semicolon ";" 39,
    Quote "'" 40,
    Backquote "`" 41,
    Shift "shift" 42,
    Backslash "\\" 43,
    Z "z" 44,
    X "x" 45,
    C "c" 46,
    V "v" 47,
    B "b" 48,
    N "n" 49,
    M "m" 50,
    Comma "," 51,
    Period "." 52,
    Slash "/" 53,
    Alt "alt" 56,
    Space "space" 57,
    F1 "f1" 59,
    F2 "f2" 60,
    F3 "f3" 61,
    F4 "f4" 62,
    F5 "f5" 63,
    F6 "f6" 64,
    F7 "f7" 65,
    F8 "f8" 66,
    F9 "f9" 67,
    F10 "f10" 68,
    F11 "f11" 87,
    F12 "f12" 88,
    Home "home" 102,
    Up "up" 103,
    PageUp "pageup" 104,
    Left "left" 105,
    Right "right" 106,
    End "end" 107,
    Down "down" 108,
    PageDown "pagedown" 109,
    Delete "delete" 111,
    Super "super" 125,
    Menu "menu" 127,
}
