//! Changes the case of text.

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;

use crate::Run;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Transform {
    #[default]
    None,
    Uppercase,
    Lowercase,
    /// Only the first letter of each word is changed.
    Capitalize,
}

/// The text that each run shows.
pub fn transform<'a>(runs: &[Run<'a>]) -> Vec<Cow<'a, str>> {
    // Words can go on from one run to the next.
    let starts = if runs
        .iter()
        .any(|run| run.style.transform == Transform::Capitalize)
    {
        word_starts(&runs.iter().map(|run| run.text).collect::<String>())
    } else {
        Vec::new()
    };
    let mut offset = 0;
    runs.iter()
        .map(|Run { text, style, .. }| {
            let start = offset;
            offset += text.len();
            match style.transform {
                Transform::None => Cow::Borrowed(*text),
                Transform::Uppercase => Cow::Owned(text.to_uppercase()),
                Transform::Lowercase => Cow::Owned(text.to_lowercase()),
                Transform::Capitalize => {
                    let mut capitalized = String::with_capacity(text.len());
                    for (index, letter) in text.char_indices() {
                        if starts.binary_search(&(start + index)).is_ok() {
                            capitalized.extend(letter.to_uppercase());
                        } else {
                            capitalized.push(letter);
                        }
                    }
                    Cow::Owned(capitalized)
                }
            }
        })
        .collect()
}

/// Where the first letter or digit of each word is.
fn word_starts(text: &str) -> Vec<usize> {
    text.split_word_bound_indices()
        .filter_map(|(start, word)| Some(start + word.find(char::is_alphanumeric)?))
        .collect()
}
