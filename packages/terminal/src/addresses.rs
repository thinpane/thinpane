//! Finds addresses in text.

use std::ops::Range;

const SCHEMES: [&str; 4] = ["https://", "http://", "file://", "mailto:"];

/// Where they are, without what's only next to them, like the end of a sentence.
pub fn find(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some((start, scheme)) = SCHEMES
        .iter()
        .filter_map(|scheme| Some((from + text[from..].find(scheme)?, scheme)))
        .min()
    {
        let rest = start + scheme.len();
        from = rest;
        // Not in the middle of a word.
        if text[..start].ends_with(|letter: char| letter.is_alphanumeric()) {
            continue;
        }
        let is_end = |letter: char| {
            letter.is_whitespace() || letter.is_control() || "<>\"`{}|\\^".contains(letter)
        };
        let length = text[rest..].find(is_end).unwrap_or(text.len() - rest);
        let end = trim(text, start, rest + length);
        if end > rest {
            found.push(start..end);
            from = end;
        }
    }
    found
}

fn trim(text: &str, start: usize, mut end: usize) -> usize {
    while let Some(last) = text[start..end].chars().next_back() {
        let count = |letter| text[start..end].matches(letter).count();
        let is_extra = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '…' | '│' => true,
            // Some addresses have them in pairs.
            ')' => count(')') > count('('),
            ']' => count(']') > count('['),
            _ => false,
        };
        if !is_extra {
            break;
        }
        end -= last.len_utf8();
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<&str> {
        find(text).into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn finds_addresses() {
        assert_eq!(
            found("See https://thinpane.org/docs, or (http://localhost:8081)."),
            ["https://thinpane.org/docs", "http://localhost:8081"]
        );
        assert_eq!(
            found("https://en.wikipedia.org/wiki/Rust_(language) 'file:///tmp/ä b'"),
            [
                "https://en.wikipedia.org/wiki/Rust_(language)",
                "file:///tmp/ä"
            ]
        );
        assert_eq!(
            found("mailto:someone@example.org!"),
            ["mailto:someone@example.org"]
        );
    }

    #[test]
    fn leaves_out_what_is_not_one() {
        assert!(found("https:// nothttp://a.b http:/a www.example.org ").is_empty());
    }
}
