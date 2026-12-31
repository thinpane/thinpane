//! Where each letter, word and line of a text is, for assistive tools.

use std::{collections::HashMap, ops::Range};

use kurbo::Rect;
use parley::{Affinity, Line, PositionedLayoutItem};

use crate::{Block, Paint, TextLayout};

/// AccessKit counts characters, and what's in them, with a byte.
const MAX_LENGTH: usize = u8::MAX as usize;

/// Characters next to each other on a line that go the same way.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    /// Where it is in the text. All of them together are the whole text.
    pub range: Range<usize>,
    pub line: usize,
    pub area: Rect,
    pub is_rtl: bool,
    /// In the order of the text. There are none in an empty line at the end.
    pub characters: Vec<Character>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Character {
    /// How many bytes it has.
    pub length: u8,
    /// How far from where the span starts, which is on the right if it goes to the left.
    pub position: f32,
    pub width: f32,
    /// A word goes up to the next one, with the space after it.
    pub starts_word: bool,
}

/// Between two characters of a span, or before or after all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanPosition {
    pub span: usize,
    pub character: usize,
}

impl TextLayout {
    /// In the order of the text.
    pub fn spans(&self) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut line_index = 0;
        for block in &self.blocks {
            for line in block.layout.lines() {
                self.add_line(&mut spans, block, &line, line_index);
                line_index += 1;
            }
        }
        self.add_rest(&mut spans, self.text.len());
        spans.into_iter().flat_map(Span::split).collect()
    }

    fn add_line(&self, spans: &mut Vec<Span>, block: &Block, line: &Line<Paint>, index: usize) {
        let metrics = line.metrics();
        let top = f64::from(block.y + metrics.block_min_coord);
        let bottom = f64::from(block.y + metrics.block_max_coord);
        // There can be views between the runs.
        let mut starts = HashMap::new();
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(glyphs) = item {
                let start = starts.entry(glyphs.run().index());
                start.or_insert_with(|| f64::from(glyphs.offset()));
            }
        }
        let line_start = f64::from(metrics.offset + metrics.inline_min_coord);
        let empty = |start: usize, x: f64, is_rtl: bool| Span {
            range: start..start,
            line: index,
            area: Rect::new(x, top, x, bottom),
            is_rtl,
            characters: Vec::new(),
        };

        // From left to right, which isn't how they're read if they go different ways.
        let mut runs: Vec<_> = line.runs().collect();
        runs.sort_by_key(|run| run.text_range().start);
        let first = spans.len();
        for run in runs {
            let start = block.start + run.text_range().start;
            if start >= self.text.len() {
                break;
            }
            self.add_rest(spans, start);
            let x = starts.get(&run.index()).copied().unwrap_or(line_start);
            let mut span = empty(start, x, run.is_rtl());
            for cluster in run.clusters() {
                let range = cluster.text_range();
                let end = (block.start + range.end).min(self.text.len());
                let is_blank = cluster.is_space_or_nbsp() || cluster.is_hard_line_break();
                let starts_word = cluster.is_word_boundary() && !is_blank;
                span.push(&self.text, end, cluster.advance(), starts_word);
            }
            if !span.characters.is_empty() {
                spans.push(span);
            }
        }
        if spans.len() == first {
            let start = (block.start + line.text_range().start).min(self.text.len());
            self.add_rest(spans, start);
            spans.push(empty(start, line_start, block.layout.is_rtl()));
        }
    }

    /// Adds what isn't laid out, like line breaks between blocks, to the last span.
    fn add_rest(&self, spans: &mut [Span], end: usize) {
        if let Some(last) = spans.last_mut()
            && last.range.end < end
        {
            last.push(&self.text, end, 0.0, false);
        }
    }
}

impl Span {
    /// Adds what's up to an index in the text, as a single character.
    fn push(&mut self, text: &str, end: usize, width: f32, starts_word: bool) {
        let mut character = Character {
            length: 0,
            position: self.area.width() as f32,
            width,
            starts_word,
        };
        while self.range.end < end {
            let limit = end.min(self.range.end + MAX_LENGTH);
            let next = text.floor_char_boundary(limit);
            character.length = (next - self.range.end) as u8;
            self.characters.push(character);
            self.range.end = next;
            // One that's too long goes on without taking space.
            character.position += character.width;
            character.width = 0.0;
            character.starts_word = false;
        }
        self.area.x1 += f64::from(width);
    }

    fn split(self) -> Vec<Self> {
        if self.characters.len() <= MAX_LENGTH {
            return vec![self];
        }
        let mut start = self.range.start;
        self.characters
            .chunks(MAX_LENGTH)
            .map(|characters| {
                let (first, last) = (characters[0], characters[characters.len() - 1]);
                let from = f64::from(first.position);
                let to = f64::from(last.position + last.width);
                let (x0, x1) = if self.is_rtl {
                    (self.area.x1 - to, self.area.x1 - from)
                } else {
                    (self.area.x0 + from, self.area.x0 + to)
                };
                let length: usize = characters.iter().map(|next| next.length as usize).sum();
                let range = start..start + length;
                start = range.end;
                let characters = characters.iter().map(|character| Character {
                    position: character.position - first.position,
                    ..*character
                });
                Self {
                    range,
                    area: Rect::new(x0, self.area.y0, x1, self.area.y1),
                    characters: characters.collect(),
                    ..self
                }
            })
            .collect()
    }

    /// Where a character starts in the text, or the end.
    fn index(&self, character: usize) -> usize {
        let before = self.characters.iter().take(character);
        let length: usize = before.map(|character| character.length as usize).sum();
        self.range.start + length
    }
}

/// Where an index in a text is. Where a line wraps, there are two such places.
pub fn find(spans: &[Span], text: &str, index: usize, affinity: Affinity) -> Option<SpanPosition> {
    let last = SpanPosition {
        span: spans.len().checked_sub(1)?,
        character: spans.last()?.characters.len(),
    };
    if affinity == Affinity::Upstream && !text[..index].ends_with('\n') {
        let before = spans
            .iter()
            .position(|span| span.range.end == index && !span.characters.is_empty());
        if let Some(span) = before {
            let character = spans[span].characters.len();
            return Some(SpanPosition { span, character });
        }
    }
    let Some(span) = spans.iter().position(|span| span.range.contains(&index)) else {
        return Some(last);
    };
    let mut end = spans[span].range.start;
    let character = spans[span].characters.iter().position(|character| {
        end += character.length as usize;
        index < end
    });
    character.map(|character| SpanPosition { span, character })
}

/// The index in the text of a position, if it's in the spans.
pub fn index_at(spans: &[Span], text: &str, position: SpanPosition) -> Option<(usize, Affinity)> {
    let span = spans.get(position.span)?;
    let length = span.characters.len();
    if position.character > length {
        return None;
    }
    let index = span.index(position.character);
    let is_after = length > 0 && position.character == length && !text[..index].ends_with('\n');
    let affinity = if is_after {
        Affinity::Upstream
    } else {
        Affinity::Downstream
    };
    Some((index, affinity))
}
