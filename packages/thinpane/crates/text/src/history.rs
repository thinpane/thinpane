//! What was done to a text, to undo it.

use std::ops::Range;

/// The oldest changes are forgotten.
const MAX_CHANGES: usize = 1000;

/// `S` is what was selected.
#[derive(Debug)]
pub struct History<S> {
    /// The newest is the last, in both.
    done: Vec<Change<S>>,
    undone: Vec<Change<S>>,
    /// Whether the next change can belong to the last one.
    is_open: bool,
}

/// Some text that was replaced by another.
#[derive(Debug, PartialEq)]
pub struct Change<S> {
    pub start: usize,
    pub removed: String,
    pub added: String,
    /// Before it.
    pub selection: S,
}

impl<S> Default for History<S> {
    fn default() -> Self {
        Self {
            done: Vec::new(),
            undone: Vec::new(),
            is_open: false,
        }
    }
}

impl<S> History<S> {
    /// Adds a change that was just made. Typing a word is undone at once, and so is
    /// deleting several characters in a row.
    pub fn add(&mut self, change: Change<S>) {
        self.undone.clear();
        let change = match self.done.last_mut() {
            Some(last) if self.is_open => last.join(change),
            _ => Some(change),
        };
        if let Some(change) = change {
            if self.done.len() == MAX_CHANGES {
                self.done.remove(0);
            }
            self.done.push(change);
        }
        self.is_open = true;
    }

    /// Keeps the next change apart from the last one.
    pub fn close(&mut self) {
        self.is_open = false;
    }

    /// Takes back the last change.
    pub fn undo(&mut self, text: &mut String) -> Option<&Change<S>> {
        let change = self.done.pop()?;
        self.close();
        text.replace_range(change.range(&change.added), &change.removed);
        self.undone.push(change);
        self.undone.last()
    }

    /// Makes the change again that was taken back last.
    pub fn redo(&mut self, text: &mut String) -> Option<&Change<S>> {
        let change = self.undone.pop()?;
        self.close();
        text.replace_range(change.range(&change.removed), &change.added);
        self.done.push(change);
        self.done.last()
    }
}

impl<S> Change<S> {
    fn range(&self, text: &str) -> Range<usize> {
        self.start..self.start + text.len()
    }

    /// Makes the next change a part of this one, or returns it if it's something else.
    fn join(&mut self, next: Self) -> Option<Self> {
        let end = self.start + self.added.len();
        if next.removed.is_empty() && next.start == end && !self.added.is_empty() {
            let starts_word = self.added.ends_with(char::is_whitespace)
                && !next.added.starts_with(char::is_whitespace);
            if starts_word {
                return Some(next);
            }
            self.added.push_str(&next.added);
            return None;
        }
        if !self.added.is_empty() || !next.added.is_empty() {
            return Some(next);
        }
        if next.start == self.start {
            self.removed.push_str(&next.removed);
        } else if next.start + next.removed.len() == self.start {
            self.removed.insert_str(0, &next.removed);
            self.start = next.start;
        } else {
            return Some(next);
        }
        None
    }
}
