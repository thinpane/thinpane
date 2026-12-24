//! Finds what's different between two versions of a text.

/// Gives each run of a text the part it has after a change, by their lengths. What was
/// added goes to the run before it, or to the first one at the start of the text.
///
/// `cursor` is a place in the new text that nothing after was changed because of, which
/// tells apart whether a letter was added before or after the same one.
pub fn follow_change(runs: &mut [usize], old: &str, new: &str, cursor: usize) {
    let suffix = common(old.chars().rev(), new[cursor..].chars().rev());
    let (old_end, new_end) = (old.len() - suffix, new.len() - suffix);
    let prefix = common(old[..old_end].chars(), new[..new_end].chars());

    let mut start = 0;
    let mut before = 0;
    for (index, length) in runs.iter_mut().enumerate() {
        let end = start + *length;
        if start < prefix && *length > 0 {
            before = index;
        }
        *length -= end.min(old_end).saturating_sub(start.max(prefix));
        start = end;
    }
    if let Some(length) = runs.get_mut(before) {
        *length += new_end - prefix;
    }
}

/// How long the same start of two texts is.
pub fn common(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> usize {
    let same = a.zip(b).take_while(|(a, b)| a == b);
    same.map(|(a, _)| a.len_utf8()).sum()
}

#[cfg(test)]
mod tests {
    use super::follow_change;

    fn changed(old: [&str; 3], new: &str, cursor: usize) -> Vec<String> {
        let mut runs = old.map(str::len);
        follow_change(&mut runs, &old.concat(), new, cursor);
        assert_eq!(runs.iter().sum::<usize>(), new.len());
        let mut rest = new;
        let parts = runs.map(|length| {
            let (part, after) = rest.split_at(length);
            rest = after;
            part.to_owned()
        });
        parts.to_vec()
    }

    #[test]
    fn keeps_what_did_not_change() {
        let old = ["", "ab", "cd"];
        assert_eq!(changed(old, "abcd", 4), old);
        // Added in, between and around them.
        assert_eq!(changed(old, "axbcd", 2), ["", "axb", "cd"]);
        assert_eq!(changed(old, "abxcd", 3), ["", "abx", "cd"]);
        assert_eq!(changed(old, "xabcd", 1), ["x", "ab", "cd"]);
        assert_eq!(changed(old, "abcdx", 5), ["", "ab", "cdx"]);
        // Where it was typed matters for the same letter.
        assert_eq!(changed(old, "abccd", 3), ["", "abc", "cd"]);
        assert_eq!(changed(old, "abccd", 4), ["", "ab", "ccd"]);
        // Removed and replaced.
        assert_eq!(changed(old, "ad", 1), ["", "a", "d"]);
        assert_eq!(changed(old, "aéd", 3), ["", "aé", "d"]);
        assert_eq!(changed(old, "", 0), ["", "", ""]);
        assert_eq!(changed(["", "", ""], "ab", 2), ["ab", "", ""]);
        assert_eq!(changed(["", "é", "è"], "éê", 4), ["", "éê", ""]);
    }
}
