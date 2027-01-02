//! What a `TextInput` does with keys and the mouse, and how it looks.

use std::{mem, ops::Range, sync::Arc};

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, Point, Rect, Size, Vec2};
use peniko::Fill;
use thinpane_runtime::{
    Offset, SubmitBehavior, TextContext, TextInput, TextInputEvent, TextInputEventKind, TextRun,
};
use thinpane_text::{
    Bounds, Deletion, Editor, Highlight, Motion, TextLayout, Unit, to_whole_pixels,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    colors::{self, or_default},
    keys::Edit,
    menu::Offer,
    text_styles::TextStyles,
};

const CURSOR_WIDTH: f64 = 1.0;

/// How much of the text's color its placeholder has, if the app doesn't choose.
const PLACEHOLDER_OPACITY: f32 = 0.45;

pub struct TextField {
    input: TextInput,
    context: TextContext,
    editor: Editor,
    styles: TextStyles,
    /// Shown while there's no text.
    placeholder: Option<TextLayout>,
    /// How many times the user has changed the text.
    event_count: i32,
    /// How far its text moved up and to the left.
    scroll: Vec2,
    /// Whether to scroll to the cursor once it's laid out with what was typed. Until then
    /// it isn't known if it gets taller instead.
    awaits_layout: bool,
    /// Whether to measure it again before the next frame, with what isn't finished.
    awaits_measuring: bool,
    /// What an input method was typing when the user did something else.
    interrupted: Option<String>,
    is_focused: bool,
    /// Whether moving the mouse selects.
    follows_mouse: bool,
    events: Vec<TextInputEvent>,
    /// What the app was told last.
    reported_selection: Option<Range<usize>>,
    reported_size: Option<(f32, f32)>,
}

/// What happened because of a key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Handled {
    /// It means nothing here.
    No,
    Yes,
    /// It's done, and should lose the focus.
    Finished,
}

impl TextField {
    pub fn new(input: TextInput, context: TextContext) -> Self {
        let styles = styles(&input);
        let editor = Editor::new(styles.text().to_owned(), input.secret);
        let mut field = Self {
            input,
            context,
            editor,
            styles,
            placeholder: None,
            event_count: 0,
            scroll: Vec2::ZERO,
            awaits_layout: false,
            awaits_measuring: false,
            interrupted: None,
            is_focused: false,
            follows_mouse: false,
            events: Vec::new(),
            reported_selection: None,
            reported_size: None,
        };
        field.lay_out();
        field.measure_again();
        field
    }

    /// Takes what the app changed.
    pub fn set(&mut self, input: TextInput) {
        // While it doesn't know of all that was typed, its text is an old one.
        let is_current = input.event_count == self.event_count;
        let text = |input: &TextInput| -> String {
            input.runs.iter().map(|run| run.text.as_str()).collect()
        };
        let is_new = text(&input) != text(&self.input);
        let styles = styles(&input);
        let is_replaced = is_current && is_new && styles.text() != self.editor.text();
        let is_restyled =
            is_current && styles.text() == self.editor.text() && styles != self.styles;
        self.input.runs.clone_from(&input.runs);
        self.input.measured_text.clone_from(&input.measured_text);
        self.input.event_count = input.event_count;
        let looks_different = self.input != input;
        self.input = input;
        if is_replaced {
            self.editor.set_text(styles.text().to_owned());
        }
        if is_replaced || is_restyled {
            self.styles = styles;
        } else {
            self.styles.set_base(&self.input.style);
        }
        if is_replaced || is_restyled || looks_different {
            self.editor.set_secret(self.input.secret);
            self.lay_out();
            self.scroll_by(Vec2::ZERO);
        }
        if is_replaced {
            self.show_cursor();
        }
        self.measure_again();
    }

    /// Changes the text or what's selected, if the app knows of all that was typed.
    pub fn edit(
        &mut self,
        event_count: i32,
        text: Option<String>,
        selection: Option<Range<usize>>,
    ) {
        if event_count != self.event_count {
            return;
        }
        if let Some(text) = text {
            let text = to_lines(&text, self.input.multiline);
            if text != self.editor.text() {
                self.editor.set_text(text);
                self.styles.follow(self.editor.text(), 0);
                self.lay_out();
                self.measure_again();
            }
        }
        if let Some(selection) = selection {
            self.editor.select_in_utf16(selection);
        }
        self.show_cursor();
        self.report_selection();
    }

    /// Has yoga use the text that's there, if it had another one.
    fn measure_again(&mut self) {
        self.awaits_measuring = false;
        if !self.is_measured() {
            self.report(TextInputEventKind::Measure);
        }
    }

    fn is_measured(&self) -> bool {
        self.input.measured_text == self.editor.composed_text()
    }

    pub fn is_multiline(&self) -> bool {
        self.input.multiline
    }

    pub fn text(&self) -> &str {
        self.editor.text()
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// Where its text starts in the view.
    pub fn text_offset(&self) -> Vec2 {
        self.origin() - self.scroll
    }

    pub fn placeholder(&self) -> &str {
        &self.input.placeholder
    }

    pub fn is_secret(&self) -> bool {
        self.input.secret
    }

    /// Shows a text that an input method hasn't finished, or none if it's empty. The app
    /// hears of it once it's typed.
    pub fn compose(&mut self, text: String, cursor: Option<Range<usize>>) {
        if text.is_empty() && self.editor.composition().is_none() {
            return;
        }
        self.editor.compose(text, cursor);
        self.awaits_measuring = true;
        self.lay_out();
        self.follow_changes();
    }

    /// Has to be called before each frame. When an input method finishes, the text is
    /// gone for a moment, and nothing should be laid out for that.
    pub fn measure_composition(&mut self) {
        if self.awaits_measuring {
            self.measure_again();
        }
    }

    /// Types what an input method hasn't finished, because the user does something else.
    pub fn interrupt(&mut self) {
        if let Some(text) = self.editor.composition().map(str::to_owned) {
            self.compose(String::new(), None);
            self.insert(&text, false);
            self.interrupted = Some(text);
        }
    }

    /// What was typed like that, since the last call.
    pub fn take_interrupted(&mut self) -> Option<String> {
        self.interrupted.take()
    }

    pub fn set_focused(&mut self, is_focused: bool) {
        if mem::replace(&mut self.is_focused, is_focused) == is_focused {
            return;
        }
        if is_focused {
            if self.input.selects_on_focus {
                self.editor.select_all();
            }
            self.report_selection();
        } else {
            self.interrupt();
            self.report(TextInputEventKind::EndEditing);
        }
    }

    /// Selects everything if there's a single line, as when it's reached with Tab.
    pub fn select_line(&mut self) {
        if !self.input.multiline {
            self.editor.select_all();
            self.report_selection();
        }
    }

    /// Does what a key means.
    pub fn press_key(&mut self, edit: &Edit, is_repeated: bool) -> Handled {
        self.interrupt();
        let page = f64::from(self.input.area.height);
        match edit {
            Edit::Type(text) => self.insert(text, false),
            Edit::Enter { shift } => {
                let submits = self.input.submit_behavior != SubmitBehavior::NewLine;
                if self.input.multiline && (*shift || !submits) {
                    self.insert("\n", false);
                } else if submits && !is_repeated {
                    self.report_key("\n");
                    self.report(TextInputEventKind::Submit);
                    if self.input.submit_behavior == SubmitBehavior::SubmitAndBlur {
                        return Handled::Finished;
                    }
                }
            }
            Edit::Delete(deletion) => self.delete(*deletion),
            Edit::Page { .. } if !self.input.multiline => return Handled::No,
            Edit::Page {
                is_backwards,
                extend,
            } => {
                let motion = if *is_backwards {
                    Motion::PageUp(page)
                } else {
                    Motion::PageDown(page)
                };
                self.move_by(motion, *extend);
            }
            Edit::Move { motion, extend } => self.move_by(*motion, *extend),
            Edit::SelectAll => {
                // The end of the text doesn't have to be seen for it.
                self.editor.select_all();
                self.report_selection();
            }
            Edit::Undo => {
                if self.editor.undo() {
                    self.changed();
                }
            }
            Edit::Redo => {
                if self.editor.redo() {
                    self.changed();
                }
            }
            // Those are for the clipboard.
            Edit::Cut | Edit::Copy | Edit::Paste => return Handled::No,
        }
        Handled::Yes
    }

    fn move_by(&mut self, motion: Motion, extend: bool) {
        self.editor.move_by(motion, extend);
        self.show_cursor();
        self.report_selection();
    }

    /// What can be copied, if something is selected.
    pub fn selected_text(&self) -> Option<&str> {
        let text = self.editor.selected_text();
        (!self.input.secret && !text.is_empty()).then_some(text)
    }

    /// What its menu can do, unless the app doesn't want one.
    pub fn menu(&self) -> Option<Offer> {
        let offer = Offer {
            cuts: true,
            pastes: true,
            copies: self.selected_text().is_some(),
            selects: !self.editor.text().is_empty(),
        };
        (!self.input.hides_menu).then_some(offer)
    }

    /// Whether a point in the view is on what's selected.
    pub fn is_selected_at(&self, point: Point) -> bool {
        let point = self.to_text(point);
        let areas = self.editor.selection_rects();
        areas.iter().any(|area| area.contains(point))
    }

    /// Deletes what's selected, and returns it.
    pub fn cut(&mut self) -> Option<String> {
        self.interrupt();
        let text = self.selected_text()?.to_owned();
        self.editor.paste("");
        self.changed();
        Some(text)
    }

    /// The MIME types of the files that the app takes when they're pasted, if it wants to know
    /// about pastes at all.
    pub fn paste_types(&self) -> Option<&[String]> {
        self.input
            .reports_pastes
            .then_some(&*self.input.paste_types)
    }

    pub fn paste(&mut self, text: &str) {
        self.interrupt();
        self.insert(text, true);
    }

    /// Changes all of the text, as if the user did.
    pub fn replace(&mut self, text: &str) {
        self.interrupt();
        self.editor.select_all();
        if !text.is_empty() {
            self.insert(text, true);
        } else if !self.editor.text().is_empty() {
            self.editor.paste("");
            self.changed();
        }
    }

    /// Changes what's selected, as if the user did.
    pub fn select_with(&mut self, select: impl FnOnce(&mut Editor) -> bool) {
        self.interrupt();
        if select(&mut self.editor) {
            self.show_cursor();
            self.report_selection();
        }
    }

    /// Types what an input method finished.
    pub fn commit(&mut self, text: &str) {
        self.compose(String::new(), None);
        self.insert(text, false);
    }

    fn insert(&mut self, text: &str, is_pasted: bool) {
        let typed = to_lines(text, self.input.multiline);
        let typed: String = typed
            .chars()
            .filter(|character| matches!(character, '\n' | '\t') || !character.is_control())
            .collect();
        if typed.is_empty() {
            return;
        }
        // As on phones, pasting isn't a key.
        if !is_pasted {
            self.report_key(&typed);
        }
        let length = self.editor.text().encode_utf16().count();
        let left = self.input.max_length + self.editor.selection_in_utf16().len();
        let typed = cut(&typed, left.saturating_sub(length));
        if !typed.is_empty() {
            if is_pasted {
                self.editor.paste(typed);
            } else {
                self.editor.insert(typed);
            }
            self.changed();
        }
    }

    fn delete(&mut self, deletion: Deletion) {
        if matches!(deletion, Deletion::Backward | Deletion::WordBackward) {
            self.report_key("");
        }
        let length = self.editor.text().len();
        self.editor.delete(deletion);
        if self.editor.text().len() != length {
            self.changed();
        }
    }

    /// Has to be called after the user changed the text.
    fn changed(&mut self) {
        self.event_count += 1;
        let cursor = self.editor.selection().end;
        self.styles.follow(self.editor.text(), cursor);
        self.lay_out();
        self.follow_changes();
        self.report(TextInputEventKind::Change);
        self.report_selection();
    }

    fn follow_changes(&mut self) {
        if self.input.multiline && !self.is_measured() {
            self.scroll_by(Vec2::ZERO);
            self.awaits_layout = true;
        } else {
            self.show_cursor();
        }
    }

    /// Puts the cursor at a point in the view, or selects around it.
    pub fn press(&mut self, point: Point, unit: Unit, extend: bool, was_focused: bool) {
        // Otherwise it wouldn't stay selected.
        self.follows_mouse = was_focused || !self.input.selects_on_focus;
        if !self.follows_mouse {
            return;
        }
        self.interrupt();
        let point = self.to_text(point);
        if extend {
            self.editor.press_extending(point);
        } else {
            self.editor.press(point, unit);
        }
        self.show_cursor();
        self.report_selection();
    }

    /// Selects up to a point in the view.
    pub fn drag(&mut self, point: Point) {
        if !self.follows_mouse {
            return;
        }
        self.interrupt();
        self.editor.drag(self.to_text(point));
        self.show_cursor();
        self.report_selection();
    }

    fn to_text(&self, point: Point) -> Point {
        point - self.text_offset()
    }

    /// Where the text starts in the view when it isn't scrolled.
    fn origin(&self) -> Vec2 {
        let area = &self.input.area;
        // A line that's too tall is still in the middle.
        let excess = self.editor.layout().height() - area.height;
        let y = if self.input.multiline || excess <= 0.0 {
            area.y
        } else {
            area.y - excess / 2.0
        };
        Vec2::new(area.x.into(), y.into())
    }

    fn area(&self) -> Size {
        Size::new(self.input.area.width.into(), self.input.area.height.into())
    }

    /// How large the text is, with the cursor also after spaces at the end.
    fn content(&self) -> Size {
        let layout = self.editor.layout();
        let width = f64::from(layout.width());
        if self.input.multiline {
            Size::new(width, layout.height().into())
        } else {
            let cursor = self.editor.cursor_rect().x1;
            Size::new(width.max(cursor), self.area().height)
        }
    }

    /// How far its text moved up and to the left.
    pub fn scroll(&self) -> Vec2 {
        self.scroll
    }

    /// How far that can be.
    pub fn scroll_range(&self) -> Vec2 {
        (self.content() - self.area()).max(Size::ZERO).to_vec2()
    }

    /// Returns what's left of the distance.
    pub fn scroll_by(&mut self, delta: Vec2) -> Vec2 {
        let wanted = self.scroll + delta;
        let range = self.scroll_range();
        let to = Vec2::new(wanted.x.clamp(0.0, range.x), wanted.y.clamp(0.0, range.y));
        if mem::replace(&mut self.scroll, to) != to {
            self.report(TextInputEventKind::Scroll);
        }
        wanted - to
    }

    /// Scrolls to the cursor if that had to wait and doesn't any more. Returns whether
    /// it did.
    pub fn follow_cursor(&mut self) -> bool {
        let follows = self.awaits_layout && self.is_measured();
        if follows {
            self.show_cursor();
        }
        follows
    }

    /// Scrolls as little as needed to have the cursor in view.
    pub fn show_cursor(&mut self) {
        self.awaits_layout = false;
        let cursor = self.cursor();
        let area = self.area();
        let nearest = |scroll: f64, space: f64, start: f64, end: f64| {
            scroll.max(end - space).min(start) - scroll
        };
        let delta = Vec2::new(
            nearest(self.scroll.x, area.width, cursor.x0, cursor.x1),
            nearest(self.scroll.y, area.height, cursor.y0, cursor.y1),
        );
        let delta = if self.input.multiline {
            delta
        } else {
            Vec2::new(delta.x, 0.0)
        };
        self.scroll_by(delta);
    }

    /// Where the cursor is in the text.
    fn cursor(&self) -> Rect {
        let rect = self.editor.cursor_rect();
        // At the end of a full line it would be cut off.
        let end = self.content().width.max(self.area().width);
        let x = rect.x0.min(end - CURSOR_WIDTH).max(0.0);
        Rect::new(x, rect.y0, x + CURSOR_WIDTH, rect.y1)
    }

    /// Where the cursor is in the view, unless that's about to change.
    pub fn cursor_in_view(&self) -> Option<Rect> {
        (!self.awaits_layout).then(|| self.cursor() + self.text_offset())
    }

    /// How often the text changed and where the cursor is in it, if there's one.
    pub fn cursor_state(&self) -> Option<(i32, usize)> {
        let has_cursor = self.is_focused && !self.input.hides_cursor && self.editor.has_cursor();
        has_cursor.then(|| (self.event_count, self.editor.cursor_index()))
    }

    fn lay_out(&mut self) {
        let unfinished = self.editor.composition_range();
        let shown = self.editor.shown_text();
        let layout = if self.input.secret {
            self.lay_out_text(&shown, unfinished, [(&self.input.style, shown.len())])
        } else {
            let runs = self.styles.runs_in(&shown, unfinished.end);
            self.lay_out_text(&shown, unfinished, runs)
        };
        self.editor.set_layout(Arc::new(layout));
        let is_empty = self.editor.composed_text().is_empty();
        let has_placeholder = is_empty && !self.input.placeholder.is_empty();
        self.placeholder = has_placeholder.then(|| {
            let mut style = self.input.style.clone();
            if self.input.placeholder_color == 0 {
                style.opacity *= PLACEHOLDER_OPACITY;
            } else {
                style.color = self.input.placeholder_color;
            }
            let text = to_lines(&self.input.placeholder, self.input.multiline);
            self.lay_out_text(&text, 0..0, [(&style, text.len())])
        });

        let layout = self.editor.layout();
        let size = (layout.width(), layout.content_height());
        if self.reported_size.replace(size) != Some(size) {
            self.report(TextInputEventKind::Resize);
        }
    }

    fn lay_out_text<'a>(
        &self,
        text: &str,
        unfinished: Range<usize>,
        runs: impl IntoIterator<Item = (&'a TextRun, usize)>,
    ) -> TextLayout {
        let TextInput {
            area,
            scale,
            multiline,
            paragraph,
            ..
        } = &self.input;
        let bounds = Bounds {
            min_width: area.width,
            max_width: if *multiline {
                area.width
            } else {
                f32::INFINITY
            },
            min_height: area.height,
            max_height: f32::INFINITY,
            scale: *scale,
        };
        self.context
            .layout_input(text, unfinished, runs, paragraph, bounds)
    }

    /// Draws it with the view's coordinates. `inside` is the view without its borders.
    pub fn draw(
        &self,
        scene: &mut impl PaintScene,
        transform: Affine,
        inside: Rect,
        shows_cursor: bool,
    ) {
        let area = self.area();
        let start = f64::from(self.input.area.x);
        // Only what's too long can reach out of it.
        let overflows = self.content().width > area.width
            || f64::from(self.editor.layout().height()) > area.height;
        if overflows {
            let clip = Rect::new(start, inside.y0, start + area.width, inside.y1);
            scene.push_clip_layer(Fill::NonZero, transform, &clip);
        }
        // By whole pixels, so that it stays sharp.
        let scale = f64::from(self.input.scale);
        let scroll = (self.scroll * scale).round() / scale;
        let transform = transform * Affine::translate(self.origin() - scroll);
        let highlight = self.is_focused.then(|| Highlight {
            areas: self.editor.selection_rects(),
            color: colors::selection(self.input.selection_color),
        });
        let layout = self.placeholder.as_ref();
        layout
            .unwrap_or(self.editor.layout())
            .draw(scene, transform, highlight.as_ref());
        if shows_cursor && self.cursor_state().is_some() {
            let color = or_default(self.input.cursor_color, self.input.style.color);
            let cursor = self.cursor();
            let area = to_whole_pixels(cursor, transform);
            // On whole pixels it could have no width.
            let width = area.width().max(1.0 / scale);
            let area = Rect::new(area.x0, area.y0, area.x0 + width, area.y1);
            let smooth = AntiAliasing::Enabled;
            scene.fill(Fill::NonZero, transform, color, None, &area, smooth);
        }
        if overflows {
            scene.pop_layer();
        }
    }

    /// What to tell the app, since the last call.
    pub fn take_events(&mut self) -> Vec<TextInputEvent> {
        mem::take(&mut self.events)
    }

    fn report_selection(&mut self) {
        let selection = self.editor.selection_in_utf16();
        // Before it's focused, it has no cursor.
        if (self.is_focused || self.reported_selection.is_some())
            && self.reported_selection.as_ref() != Some(&selection)
        {
            self.reported_selection = Some(selection);
            self.report(TextInputEventKind::Select);
        }
    }

    fn report_key(&mut self, key: &str) {
        self.push_event(TextInputEventKind::Key, key.to_owned());
    }

    fn report(&mut self, kind: TextInputEventKind) {
        self.push_event(kind, String::new());
    }

    fn push_event(&mut self, kind: TextInputEventKind, key: String) {
        let selection = self.editor.selection_in_utf16();
        let count = |index: usize| i32::try_from(index).unwrap_or(i32::MAX);
        let (content_width, content_height) = self.reported_size.unwrap_or_default();
        let text = if kind == TextInputEventKind::Measure {
            self.editor.composed_text().into_owned()
        } else {
            self.editor.text().to_owned()
        };
        self.events.push(TextInputEvent {
            kind,
            key,
            text,
            selection_start: count(selection.start),
            selection_end: count(selection.end),
            event_count: self.event_count,
            content_width,
            content_height,
            scroll: Offset {
                x: self.scroll.x as f32,
                y: self.scroll.y as f32,
            },
        });
    }
}

fn styles(input: &TextInput) -> TextStyles {
    TextStyles::new(input, |text| to_lines(text, input.multiline))
}

/// The text with `\n` for all line breaks, or none if it has to be a single line.
fn to_lines(text: &str, multiline: bool) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if multiline {
        text
    } else {
        text.replace('\n', "")
    }
}

/// As much of a text as fits in a length that's counted like JavaScript does, without
/// parts of characters.
fn cut(text: &str, max_length: usize) -> &str {
    let mut length = 0;
    let end = text.grapheme_indices(true).find_map(|(index, grapheme)| {
        length += grapheme.encode_utf16().count();
        (length > max_length).then_some(index)
    });
    &text[..end.unwrap_or(text.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_between_characters() {
        assert_eq!(cut("abc", 5), "abc");
        assert_eq!(cut("abc", 2), "ab");
        assert_eq!(cut("abc", 0), "");
        // The family counts as 8.
        assert_eq!(cut("a👨‍👩‍👧", 8), "a");
        assert_eq!(cut("a👨‍👩‍👧", 9), "a👨‍👩‍👧");
    }

    #[test]
    fn normalizes_line_breaks() {
        assert_eq!(to_lines("a\r\nb\rc\n", true), "a\nb\nc\n");
        assert_eq!(to_lines("a\r\nb\rc\n", false), "abc");
    }
}
