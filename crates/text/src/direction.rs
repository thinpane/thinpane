//! Finds which way each paragraph of a text goes.

use std::ops::Range;

use icu_properties::{CodePointMapData, props::BidiClass};
use parley::BaseDirection;

/// Splits a text where its direction changes. Parley has a single direction for all
/// it lays out together, but each paragraph has its own. The line break between two
/// parts is in neither.
pub fn split(text: &str) -> Vec<(Range<usize>, BaseDirection)> {
    let whole = || vec![(0..text.len(), BaseDirection::Auto)];
    // Most text has only one paragraph, or no letters that go to the left.
    if text.is_ascii() || !text.contains('\n') {
        return whole();
    }
    let mut parts: Vec<(Range<usize>, BaseDirection)> = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        let range = start..start + content.len();
        start += line.len();
        let is_blank = content.trim().is_empty();
        let direction = direction(content);
        match parts.last_mut() {
            // Nobody sees which way blank lines go.
            Some((last, last_direction)) if is_blank || *last_direction == direction => {
                last.end = range.end;
            }
            None if is_blank => {}
            Some(_) => parts.push((range, direction)),
            None => parts.push((0..range.end, direction)),
        }
    }
    if parts.len() < 2 {
        return whole();
    }
    if text.ends_with('\n') {
        // It has an empty line after it.
        parts.last_mut().unwrap().0.end = text.len();
    }
    parts
}

/// The direction of the first letter that has one, like Unicode says.
fn direction(paragraph: &str) -> BaseDirection {
    let classes = CodePointMapData::<BidiClass>::new();
    let mut isolates = 0;
    for character in paragraph.chars() {
        match classes.get(character) {
            BidiClass::LeftToRightIsolate
            | BidiClass::RightToLeftIsolate
            | BidiClass::FirstStrongIsolate => isolates += 1,
            BidiClass::PopDirectionalIsolate if isolates > 0 => isolates -= 1,
            BidiClass::LeftToRight if isolates == 0 => return BaseDirection::Ltr,
            BidiClass::RightToLeft | BidiClass::ArabicLetter if isolates == 0 => {
                return BaseDirection::Rtl;
            }
            _ => {}
        }
    }
    BaseDirection::Ltr
}
