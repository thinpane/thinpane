//! Text that's being edited: where the cursor is, what's selected, and how keys and the
//! mouse change that.

use std::{borrow::Cow, mem, ops::Range, sync::Arc};

use kurbo::{Point, Rect};
use parley::{Affinity, BoundingBox, Cursor, Selection};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Block, TextLayout,
    change::common,
    fonts,
    history::{Change, History},
    spans::{self, Span, SpanPosition},
};

/// Shown for each character of a secret.
const BULLET: &str = "•";

/// It doesn't lay out its text itself. After a change, it needs a layout of
/// [`Editor::shown_text`] before anything else is done with it.
#[derive(Debug)]
pub struct Editor {
    text: String,
    is_secret: bool,
    layout: Arc<TextLayout>,
    /// The end of the selection that stays in place, and the one that moves.
    anchor: Caret,
    focus: Caret,
    /// Where the cursor was before it went through shorter lines.
    column: Option<f64>,
    /// What the mouse selected when it was pressed, and in which steps.
    pressed: Range<usize>,
    unit: Unit,
    composition: Option<Composition>,
    /// With the anchor and the focus.
    history: History<(Caret, Caret)>,
}

/// Text of an input method that isn't finished. It's shown instead of what's selected.
#[derive(Debug, PartialEq)]
struct Composition {
    text: String,
    /// Where the cursor is in it, or which part is being changed.
    cursor: Option<Range<usize>>,
}

/// Between two characters. When a line wraps there, it's at the end of that line or at
/// the start of the next.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Caret {
    index: usize,
    affinity: Affinity,
}

/// How far the cursor moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    /// By a height.
    PageUp(f64),
    PageDown(f64),
    LineStart,
    LineEnd,
    Start,
    End,
}

/// What to delete next to the cursor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Deletion {
    Backward,
    Forward,
    WordBackward,
    WordForward,
}

/// What the mouse selects.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Unit {
    #[default]
    Character,
    Word,
    /// Up to the line breaks around it.
    Paragraph,
}

/// Where the mouse is, for a text that can have others next to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// Before all of the text.
    Start,
    At(Point),
    /// After all of it.
    End,
}

impl From<Point> for Spot {
    fn from(point: Point) -> Self {
        Self::At(point)
    }
}

impl Caret {
    /// At the end of all of a text.
    fn end(text: &str) -> Self {
        Self {
            index: text.len(),
            affinity: Affinity::Upstream,
        }
    }

    /// After a text that starts at an index, and next to it.
    fn after(start: usize, text: &str) -> Self {
        Self {
            index: start + text.len(),
            affinity: if text.ends_with('\n') || text.is_empty() {
                Affinity::Downstream
            } else {
                Affinity::Upstream
            },
        }
    }
}

impl Editor {
    /// The cursor is at the end. The text's lines end with `\n` only. The layout is
    /// replaced by the first call of [`Editor::set_layout`].
    pub fn new(text: String, is_secret: bool) -> Self {
        let end = Caret::end(&text);
        Self {
            text,
            is_secret,
            layout: Arc::new(TextLayout::empty()),
            anchor: end,
            focus: end,
            column: None,
            pressed: 0..0,
            unit: Unit::default(),
            composition: None,
            history: History::default(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// What to lay out.
    pub fn shown_text(&self) -> Cow<'_, str> {
        let text = self.composed_text();
        if self.is_secret {
            BULLET.repeat(text.graphemes(true).count()).into()
        } else {
            text
        }
    }

    /// The text with what isn't finished.
    pub fn composed_text(&self) -> Cow<'_, str> {
        let text = self.text.as_str();
        match &self.composition {
            Some(composition) => {
                let Range { start, end } = self.selection();
                [&text[..start], &composition.text, &text[end..]]
                    .concat()
                    .into()
            }
            None => text.into(),
        }
    }

    /// Shows a text that an input method hasn't finished, or none if it's empty. The
    /// cursor is hidden without a place in it. Until this is empty again, nothing else
    /// than the whole text and what's selected can be changed.
    pub fn compose(&mut self, text: String, cursor: Option<Range<usize>>) {
        self.composition = (!text.is_empty()).then_some(Composition { text, cursor });
    }

    /// The text that isn't finished.
    pub fn composition(&self) -> Option<&str> {
        Some(&self.composition.as_ref()?.text)
    }

    /// Where that is in what's shown.
    pub fn composition_range(&self) -> Range<usize> {
        let start = self.selection().start;
        let length = self.composition().map_or(0, str::len);
        self.shown(start)..self.shown(start + length)
    }

    /// Whether there's a cursor, and not something that's selected instead.
    pub fn has_cursor(&self) -> bool {
        match &self.composition {
            Some(composition) => composition.cursor.as_ref().is_some_and(Range::is_empty),
            None => self.selection().is_empty(),
        }
    }

    /// The cursor's index in the text with what isn't finished.
    pub fn cursor_index(&self) -> usize {
        self.active_range().end
    }

    /// What's selected in the text with what isn't finished.
    fn active_range(&self) -> Range<usize> {
        let selection = self.selection();
        let Some(Composition { text, cursor }) = &self.composition else {
            return selection;
        };
        let cursor = cursor.clone().unwrap_or(text.len()..text.len());
        selection.start + cursor.start..selection.start + cursor.end
    }

    pub fn layout(&self) -> &TextLayout {
        &self.layout
    }

    pub fn set_layout(&mut self, layout: Arc<TextLayout>) {
        debug_assert_eq!(layout.text(), self.shown_text());
        self.layout = layout;
    }

    pub fn set_secret(&mut self, is_secret: bool) {
        self.is_secret = is_secret;
    }

    /// Replaces all of the text. The cursor stays where it is among what didn't change,
    /// and there's nothing to undo any more.
    pub fn set_text(&mut self, text: String) {
        let prefix = common(self.text.chars(), text.chars());
        let suffix = common(
            self.text[prefix..].chars().rev(),
            text[prefix..].chars().rev(),
        );
        let (old_end, new_end) = (self.text.len() - suffix, text.len() - suffix);
        for caret in [&mut self.anchor, &mut self.focus] {
            if caret.index >= old_end {
                caret.index = caret.index - old_end + new_end;
            } else if caret.index > prefix {
                caret.index = new_end;
            }
        }
        self.text = text;
        self.column = None;
        self.history = History::default();
    }

    /// What's selected, which is empty where the cursor is without a selection.
    pub fn selection(&self) -> Range<usize> {
        let (a, b) = (self.anchor.index, self.focus.index);
        a.min(b)..a.max(b)
    }

    /// The same, counted like JavaScript does.
    pub fn selection_in_utf16(&self) -> Range<usize> {
        let Range { start, end } = self.selection();
        let count = |text: &str| text.encode_utf16().count();
        let start_in_utf16 = count(&self.text[..start]);
        start_in_utf16..start_in_utf16 + count(&self.text[start..end])
    }

    /// Selects a range counted like JavaScript does, as far as there's text.
    pub fn select_in_utf16(&mut self, range: Range<usize>) {
        let find = |wanted: usize| {
            let mut count = 0;
            for (index, character) in self.text.char_indices() {
                if count >= wanted {
                    return index;
                }
                count += character.len_utf16();
            }
            self.text.len()
        };
        self.select(find(range.start)..find(range.end));
    }

    /// Where the selection's ends are in the layout's spans: the one that stays in place,
    /// and the one that moves.
    pub fn selection_in(&self, spans: &[Span]) -> Option<(SpanPosition, SpanPosition)> {
        let (anchor, focus) = if self.composition.is_some() {
            let Range { start, end } = self.active_range();
            let at = |index, affinity| Caret { index, affinity };
            (at(start, Affinity::Upstream), at(end, Affinity::Upstream))
        } else {
            (self.anchor, self.focus)
        };
        let find = |caret: Caret| {
            let index = self.shown(caret.index);
            spans::find(spans, self.layout.text(), index, caret.affinity)
        };
        Some((find(anchor)?, find(focus)?))
    }

    /// Selects what's between two places in the layout's spans. Returns false if they aren't
    /// there.
    pub fn select_in(&mut self, spans: &[Span], anchor: SpanPosition, focus: SpanPosition) -> bool {
        let caret = |position| {
            let (index, affinity) = spans::index_at(spans, self.layout.text(), position)?;
            Some(Caret {
                index: self.unshown(index),
                affinity,
            })
        };
        let (Some(anchor), Some(focus)) = (caret(anchor), caret(focus)) else {
            return false;
        };
        self.history.close();
        (self.anchor, self.focus) = (anchor, focus);
        self.column = None;
        true
    }

    pub fn select_all(&mut self) {
        self.select(0..self.text.len());
    }

    fn select(&mut self, range: Range<usize>) {
        // Apps can select what's selected already after each change.
        if range != self.selection() {
            self.history.close();
        }
        self.anchor = Caret {
            index: range.start,
            affinity: Affinity::Downstream,
        };
        self.focus = Caret {
            index: range.end,
            affinity: Affinity::Upstream,
        };
        self.column = None;
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    /// Does the same as [`Editor::insert`], but it's undone on its own.
    pub fn paste(&mut self, text: &str) {
        self.history.close();
        self.insert(text);
        self.history.close();
    }

    /// Takes back the last change. Returns false if there's none.
    pub fn undo(&mut self) -> bool {
        let Some(change) = self.history.undo(&mut self.text) else {
            return false;
        };
        (self.anchor, self.focus) = change.selection;
        self.column = None;
        true
    }

    /// Makes the change again that was taken back last. Returns false if there's none.
    pub fn redo(&mut self) -> bool {
        let Some(change) = self.history.redo(&mut self.text) else {
            return false;
        };
        let caret = Caret::after(change.start, &change.added);
        self.put_cursor(caret);
        true
    }

    /// Replaces what's selected, and puts the cursor after it.
    pub fn insert(&mut self, text: &str) {
        self.replace(self.selection(), text);
    }

    /// Deletes what's selected, or else something next to the cursor.
    pub fn delete(&mut self, deletion: Deletion) {
        let selection = self.selection();
        let index = selection.start;
        let range = if !selection.is_empty() {
            selection
        } else {
            match deletion {
                Deletion::Backward => self.before(index)..index,
                Deletion::Forward => {
                    let next = self.text[index..].graphemes(true).next();
                    index..index + next.map_or(0, str::len)
                }
                Deletion::WordBackward => self.word_from(self.focus, false)..index,
                Deletion::WordForward => index..self.word_from(self.focus, true),
            }
        };
        self.replace(range, "");
    }

    /// Where what a single press of Backspace deletes starts. Accents go one by one, as
    /// they were typed, but emoji and line breaks go as a whole.
    fn before(&self, index: usize) -> usize {
        let Some(last) = self.text[..index].graphemes(true).next_back() else {
            return index;
        };
        let is_whole = last == "\n" || last == "\r\n" || fonts::may_have_emoji(last);
        let character = last.chars().next_back().map_or(0, char::len_utf8);
        index - if is_whole { last.len() } else { character }
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        if range.is_empty() && text.is_empty() {
            return;
        }
        self.history.add(Change {
            start: range.start,
            removed: self.text[range.clone()].to_owned(),
            added: text.to_owned(),
            selection: (self.anchor, self.focus),
        });
        self.text.replace_range(range.clone(), text);
        self.put_cursor(Caret::after(range.start, text));
    }

    fn put_cursor(&mut self, caret: Caret) {
        (self.anchor, self.focus) = (caret, caret);
        self.column = None;
    }

    /// Moves the cursor. With `extend`, everything on its way is selected or not any
    /// more.
    pub fn move_by(&mut self, motion: Motion, extend: bool) {
        self.history.close();
        let column = self.column.take();
        let selection = self.selection();
        let next = match motion {
            // It goes to that side of the selection first.
            Motion::Left | Motion::Right if !extend && !selection.is_empty() => {
                let (block, _) = self.cursor(self.focus);
                let is_end = (motion == Motion::Right) != self.layout.blocks[block].layout.is_rtl();
                if is_end == (self.focus.index > self.anchor.index) {
                    self.focus
                } else {
                    self.anchor
                }
            }
            Motion::Left => self.step(self.focus, false, false),
            Motion::Right => self.step(self.focus, true, false),
            Motion::WordLeft => self.step(self.focus, false, true),
            Motion::WordRight => self.step(self.focus, true, true),
            Motion::Up | Motion::Down | Motion::PageUp(_) | Motion::PageDown(_) => {
                let x = column.unwrap_or_else(|| self.rect(self.focus).x0);
                self.column = Some(x);
                self.vertical(motion, x)
            }
            Motion::LineStart | Motion::LineEnd => {
                let (block, cursor) = self.cursor(self.focus);
                let layout = &self.layout.blocks[block].layout;
                let line = Selection::from(cursor);
                let line = if motion == Motion::LineStart {
                    line.line_start(layout, false)
                } else {
                    line.line_end(layout, false)
                };
                self.caret(block, line.focus())
            }
            Motion::Start => Caret::default(),
            Motion::End => Caret::end(&self.text),
        };
        self.focus = next;
        if !extend {
            self.anchor = next;
        }
    }

    /// Whether the cursor has nowhere to go in this text.
    pub fn is_at_edge(&self, motion: Motion) -> bool {
        if self.layout.blocks.is_empty() {
            return true;
        }
        let stays = |right, by_word| self.step(self.focus, right, by_word) == self.focus;
        match motion {
            Motion::Left => stays(false, false),
            Motion::Right => stays(true, false),
            Motion::WordLeft => stays(false, true),
            Motion::WordRight => stays(true, true),
            Motion::Up | Motion::PageUp(_) => self.line() == 0,
            Motion::Down | Motion::PageDown(_) => self.line() + 1 == self.layout.line_count(),
            Motion::LineStart | Motion::LineEnd => true,
            Motion::Start => self.focus.index == 0,
            Motion::End => self.focus.index == self.text.len(),
        }
    }

    /// Whether it's towards the end of the text where the cursor is.
    pub fn is_forward(&self, motion: Motion) -> bool {
        let is_rtl = || {
            let has_text = !self.layout.blocks.is_empty();
            has_text
                && self.layout.blocks[self.cursor(self.focus).0]
                    .layout
                    .is_rtl()
        };
        match motion {
            Motion::Left | Motion::WordLeft => is_rtl(),
            Motion::Right | Motion::WordRight => !is_rtl(),
            Motion::Up | Motion::PageUp(_) | Motion::LineStart | Motion::Start => false,
            Motion::Down | Motion::PageDown(_) | Motion::LineEnd | Motion::End => true,
        }
    }

    /// Selects up to the first or last line, as if the cursor came from another text above or
    /// below. `column` is where it was there, and where it goes on.
    pub fn extend_to_line(&mut self, is_last: bool, column: f64) {
        let mut lines = self.layout.line_extents();
        let line = if is_last { lines.last() } else { lines.next() };
        if let Some(line) = line {
            let point = Point::new(column, f64::midpoint(line.start, line.end));
            self.focus = self.caret_at(point);
            self.column = Some(column);
        }
    }

    /// The line that the cursor is in.
    fn line(&self) -> usize {
        let y = self.rect(self.focus).center().y;
        self.line_at(y)
    }

    fn line_at(&self, y: f64) -> usize {
        let lines = self.layout.line_extents();
        lines
            .take_while(|line| line.start <= y)
            .count()
            .saturating_sub(1)
    }

    /// Starts selecting with the mouse, by a unit at a time.
    pub fn press(&mut self, spot: impl Into<Spot>, unit: Unit) {
        let spot = spot.into();
        self.history.close();
        self.unit = unit;
        if unit == Unit::Character {
            self.put_cursor(self.caret_in(spot));
        } else {
            self.select(self.unit_in(spot));
        }
        self.pressed = self.selection();
    }

    /// Selects from where the selection started to a spot.
    pub fn press_extending(&mut self, spot: impl Into<Spot>) {
        self.unit = Unit::Character;
        self.pressed = self.anchor.index..self.anchor.index;
        self.drag(spot);
    }

    /// Selects from where the mouse was pressed to a spot.
    pub fn drag(&mut self, spot: impl Into<Spot>) {
        let spot = spot.into();
        self.history.close();
        self.column = None;
        if self.unit == Unit::Character {
            self.focus = self.caret_in(spot);
            return;
        }
        let Range { start, end } = self.unit_in(spot);
        let pressed = self.pressed.clone();
        if start < pressed.start {
            self.select(start..pressed.end);
            mem::swap(&mut self.anchor, &mut self.focus);
        } else {
            self.select(pressed.start..end.max(pressed.end));
        }
    }

    /// Where the cursor is. It has no width.
    pub fn cursor_rect(&self) -> Rect {
        if self.composition.is_none() {
            return self.rect(self.focus);
        }
        self.rect(Caret {
            index: self.cursor_index(),
            affinity: Affinity::Upstream,
        })
    }

    /// The areas behind what's selected.
    pub fn selection_rects(&self) -> Vec<Rect> {
        let Range { start, end } = self.active_range();
        let (start, end) = (self.shown(start), self.shown(end));
        let mut rects = Vec::new();
        for (index, block) in self.layout.blocks.iter().enumerate() {
            let last = self.end_of_block(index);
            let (from, to) = (start.max(block.start), end.min(last));
            if from < to {
                let cursor = |index, affinity| {
                    Cursor::from_byte_index(&block.layout, index - block.start, affinity)
                };
                let selection = Selection::new(
                    cursor(from, Affinity::Downstream),
                    cursor(to, Affinity::Upstream),
                );
                let areas = selection.geometry(&block.layout).into_iter();
                rects.extend(areas.map(|(area, _)| block.to_text(area)));
            }
        }
        rects
    }

    fn rect(&self, caret: Caret) -> Rect {
        let (block, cursor) = self.cursor(caret);
        let block = &self.layout.blocks[block];
        block.to_text(cursor.geometry(&block.layout, 0.0))
    }

    /// The cursor for Parley, and the block it's in.
    fn cursor(&self, caret: Caret) -> (usize, Cursor) {
        let index = self.shown(caret.index);
        let blocks = &self.layout.blocks;
        let after = blocks.partition_point(|block| block.start <= index);
        let mut block = after.saturating_sub(1);
        if block > 0
            && caret.affinity == Affinity::Upstream
            && self.end_of_block(block - 1) == index
        {
            block -= 1;
        }
        let index = index - blocks[block].start;
        let cursor = Cursor::from_byte_index(&blocks[block].layout, index, caret.affinity);
        (block, cursor)
    }

    fn caret(&self, block: usize, cursor: Cursor) -> Caret {
        // If the text was cut, a block knows of more than it shows.
        let index = self.layout.blocks[block].start + cursor.index();
        Caret {
            index: self.unshown(index.min(self.end_of_block(block))),
            affinity: cursor.affinity(),
        }
    }

    /// Where a block's text ends, without the line break after it. There's none before
    /// the last line of a text that was cut.
    fn end_of_block(&self, block: usize) -> usize {
        let text = &self.layout.text;
        match self.layout.blocks.get(block + 1) {
            Some(next) => {
                let text = &text[..next.start];
                text.strip_suffix('\n').unwrap_or(text).len()
            }
            None => text.len(),
        }
    }

    /// The next character or word on a side.
    fn step(&self, caret: Caret, right: bool, by_word: bool) -> Caret {
        let (block, cursor) = self.cursor(caret);
        let layout = &self.layout.blocks[block].layout;
        let next = match (right, by_word) {
            (false, false) => cursor.previous_visual(layout),
            (true, false) => cursor.next_visual(layout),
            (false, true) => cursor.previous_visual_word(layout),
            (true, true) => cursor.next_visual_word(layout),
        };
        let index = self.layout.blocks[block].start + next.index();
        if next != cursor && index <= self.end_of_block(block) {
            return self.caret(block, next);
        }
        let is_forward = right != layout.is_rtl();
        // Where a text was cut, Parley doesn't find the letter before the cursor.
        let shown = self.shown(caret.index);
        if !is_forward && shown > self.layout.blocks[block].start {
            let before = self.layout.text[..shown].graphemes(true).next_back();
            let before = Caret {
                index: self.unshown(shown - before.map_or(0, str::len)),
                affinity: Affinity::Downstream,
            };
            return if by_word {
                self.step(before, right, true)
            } else {
                before
            };
        }
        match self.next_block(block, is_forward) {
            // Without a line break in between, that's the same place.
            Some(next) if next.index == caret.index && next != caret => {
                self.step(next, right, by_word)
            }
            next => next.unwrap_or(caret),
        }
    }

    /// The start of the next block, or the end of the one before.
    fn next_block(&self, block: usize, is_forward: bool) -> Option<Caret> {
        let (index, affinity) = if is_forward {
            let next = self.layout.blocks.get(block + 1)?;
            (next.start, Affinity::Downstream)
        } else {
            (self.end_of_block(block.checked_sub(1)?), Affinity::Upstream)
        };
        Some(Caret {
            index: self.unshown(index),
            affinity,
        })
    }

    /// Where the next word in the text starts, or where this one or the one before does.
    fn word_from(&self, caret: Caret, is_forward: bool) -> usize {
        let (block, cursor) = self.cursor(caret);
        let layout = &self.layout.blocks[block].layout;
        let next = if is_forward {
            cursor.next_logical_word(layout)
        } else {
            cursor.previous_logical_word(layout)
        };
        if next.index() != cursor.index() {
            return self.caret(block, next).index;
        }
        let next = self.next_block(block, is_forward);
        next.map_or(caret.index, |next| next.index)
    }

    fn vertical(&self, motion: Motion, x: f64) -> Caret {
        let lines: Vec<_> = self.layout.line_extents().collect();
        let y = self.rect(self.focus).center().y;
        let current = self.line_at(y);
        let next = match motion {
            Motion::Up => current.checked_sub(1),
            Motion::Down => Some(current + 1),
            // At least by a line.
            Motion::PageUp(height) => {
                (current > 0).then(|| self.line_at(y - height).min(current - 1))
            }
            Motion::PageDown(height) => Some(self.line_at(y + height).max(current + 1)),
            _ => Some(current),
        };
        let Some(next) = next else {
            return Caret::default();
        };
        match lines.get(next) {
            Some(line) => self.caret_at(Point::new(x, f64::midpoint(line.start, line.end))),
            None => Caret {
                index: self.text.len(),
                affinity: Affinity::Upstream,
            },
        }
    }

    /// The block closest to a point, and the point in it.
    fn block_at(&self, point: Point) -> (usize, f32, f32) {
        let blocks = &self.layout.blocks;
        let after = blocks.partition_point(|block| f64::from(block.y) <= point.y);
        let index = after.saturating_sub(1);
        let block = &blocks[index];
        let height = f64::from(block.layout.height());
        // Past the edges it's the first or last line.
        let y = (point.y - f64::from(block.y)).clamp(0.0, (height - 0.5).max(0.0));
        (index, point.x as f32, y as f32)
    }

    fn caret_at(&self, point: Point) -> Caret {
        let (block, x, y) = self.block_at(point);
        let cursor = Cursor::from_point(&self.layout.blocks[block].layout, x, y);
        self.caret(block, cursor)
    }

    fn caret_in(&self, spot: Spot) -> Caret {
        match spot {
            Spot::Start => Caret::default(),
            Spot::At(point) => self.caret_at(point),
            Spot::End => Caret::end(&self.text),
        }
    }

    /// The word or paragraph in a spot, which is empty outside of the text.
    fn unit_in(&self, spot: Spot) -> Range<usize> {
        match spot {
            Spot::Start => 0..0,
            Spot::At(point) => self.unit_at(point),
            Spot::End => self.text.len()..self.text.len(),
        }
    }

    /// The word or paragraph at a point.
    fn unit_at(&self, point: Point) -> Range<usize> {
        if self.unit == Unit::Paragraph {
            let index = self.caret_at(point).index;
            let (before, after) = self.text.split_at(index);
            let start = before.rfind('\n').map_or(0, |index| index + 1);
            let length = after.find('\n').unwrap_or(after.len());
            return start..index + length;
        }
        let (block, x, y) = self.block_at(point);
        let layout = &self.layout.blocks[block].layout;
        let selection = Selection::word_from_point(layout, x, y);
        let start = self.caret(block, selection.anchor()).index;
        let end = self.caret(block, selection.focus()).index;
        start.min(end)..start.max(end)
    }

    /// From an index in the text, with what isn't finished, to one in what's shown.
    fn shown(&self, index: usize) -> usize {
        if self.is_secret {
            let text = self.composed_text();
            text[..index].graphemes(true).count() * BULLET.len()
        } else {
            index
        }
    }

    fn unshown(&self, index: usize) -> usize {
        if self.is_secret {
            let mut graphemes = self.text.grapheme_indices(true);
            let grapheme = graphemes.nth(index / BULLET.len());
            grapheme.map_or(self.text.len(), |(index, _)| index)
        } else {
            index
        }
    }
}

impl Block {
    fn to_text(&self, area: BoundingBox) -> Rect {
        let y = f64::from(self.y);
        Rect::new(area.x0, area.y0 + y, area.x1, area.y1 + y)
    }
}

impl TextLayout {
    fn empty() -> Self {
        Self {
            text: String::new(),
            blocks: Vec::new(),
            width: 0.0,
            height: 0.0,
            top: 0.0,
        }
    }

    /// From where to where each line goes.
    fn line_extents(&self) -> impl Iterator<Item = Range<f64>> {
        self.blocks.iter().flat_map(|block| {
            block.layout.lines().map(|line| {
                let metrics = line.metrics();
                let top = block.y + metrics.block_min_coord;
                let bottom = block.y + metrics.block_max_coord;
                top.into()..bottom.into()
            })
        })
    }
}
