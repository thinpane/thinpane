//! Which parts of a `TextInput`'s text have which style.

use thinpane_runtime::{TextInput, TextRun};
use thinpane_text::follow_change;

#[derive(PartialEq)]
pub struct TextStyles {
    text: String,
    /// The first is the field's own, for what's typed at the start.
    runs: Vec<TextRun>,
    /// How much of the text has each.
    lengths: Vec<usize>,
}

impl TextStyles {
    /// Those the app wants, for its text without other line breaks than `to_lines`
    /// leaves.
    pub fn new(input: &TextInput, to_lines: impl Fn(&str) -> String) -> Self {
        let mut styles = Self {
            text: String::new(),
            runs: vec![input.style.clone()],
            lengths: vec![0],
        };
        for run in &input.runs {
            let text = to_lines(&run.text);
            styles.text += &text;
            styles.lengths.push(text.len());
            styles.runs.push(TextRun {
                text: String::new(),
                ..run.clone()
            });
        }
        styles
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Changes the field's own style.
    pub fn set_base(&mut self, style: &TextRun) {
        self.runs[0].clone_from(style);
    }

    /// Has to be called when the text changed. What was typed looks like what's before
    /// it. The cursor is after the change.
    pub fn follow(&mut self, text: &str, cursor: usize) {
        self.lengths = self.lengths_in(text, cursor);
        text.clone_into(&mut self.text);
    }

    /// The styles of the text with a change that isn't finished.
    pub fn runs_in(&self, text: &str, cursor: usize) -> impl Iterator<Item = (&TextRun, usize)> {
        self.runs.iter().zip(self.lengths_in(text, cursor))
    }

    fn lengths_in(&self, text: &str, cursor: usize) -> Vec<usize> {
        let mut lengths = self.lengths.clone();
        if text != self.text {
            follow_change(&mut lengths, &self.text, text, cursor);
        }
        lengths
    }
}
