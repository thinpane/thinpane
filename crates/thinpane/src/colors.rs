//! Colors that apps can choose for text, where 0 means that they don't.

use peniko::Color;

/// Behind what's selected, if the app doesn't choose.
const SELECTION: u32 = 0x6633_90ff;

pub fn selection(chosen: u32) -> Color {
    or_default(chosen, SELECTION)
}

pub fn or_default(chosen: u32, default: u32) -> Color {
    let [a, r, g, b] = if chosen == 0 { default } else { chosen }.to_be_bytes();
    Color::from_rgba8(r, g, b, a)
}
