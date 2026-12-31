//! Checks how text is edited.

use std::{num::NonZeroUsize, sync::Arc};

use kurbo::{Point, Rect};
use thinpane_text::{
    Bounds, Deletion, Editor, Motion, Paragraph, Run, SpanPosition, Style, TextContext, Unit,
};

/// Lines are 20 tall.
struct Field {
    editor: Editor,
    context: TextContext,
    width: f32,
}

impl Field {
    /// The cursor is at the `|`, and between two of them is what's selected.
    fn new(marked: &str) -> Self {
        Self::with_width(marked, f32::INFINITY)
    }

    fn with_width(marked: &str, width: f32) -> Self {
        let start = marked.find('|').expect("it has a cursor");
        let end = marked.rfind('|').unwrap().saturating_sub(1).max(start);
        let mut field = Self {
            editor: Editor::new(marked.replace('|', ""), false),
            context: TextContext::default(),
            width,
        };
        let text = field.editor.text();
        let count = |end: usize| text[..end].encode_utf16().count();
        let range = count(start)..count(end);
        field.editor.select_in_utf16(range);
        field.lay_out();
        field
    }

    fn lay_out(&mut self) {
        let style = Style {
            line_height: Some(20.0),
            ..Style::default()
        };
        let text = self.editor.shown_text().into_owned();
        let layout = self.context.layout(
            &[Run::text(&text, style)],
            Paragraph {
                keeps_empty_line: true,
                ..Paragraph::default()
            },
            Bounds {
                min_width: 0.0,
                max_width: self.width,
                min_height: 0.0,
                max_height: f32::INFINITY,
                scale: 1.0,
            },
        );
        self.editor.set_layout(Arc::new(layout));
    }

    fn marked(&self) -> String {
        let selection = self.editor.selection();
        let mut marked = self.editor.text().to_owned();
        marked.insert(selection.end, '|');
        if !selection.is_empty() {
            marked.insert(selection.start, '|');
        }
        marked
    }

    fn insert(&mut self, text: &str) -> String {
        self.editor.insert(text);
        self.lay_out();
        self.marked()
    }

    fn delete(&mut self, deletion: Deletion) -> String {
        self.editor.delete(deletion);
        self.lay_out();
        self.marked()
    }

    fn move_by(&mut self, motion: Motion) -> String {
        self.editor.move_by(motion, false);
        self.marked()
    }

    fn select_by(&mut self, motion: Motion) -> String {
        self.editor.move_by(motion, true);
        self.marked()
    }

    /// Right before a character.
    fn point(&mut self, index: usize) -> Point {
        let selection = self.editor.selection_in_utf16();
        self.editor.select_in_utf16(index..index);
        let point = self.editor.cursor_rect().center() + (0.1, 0.0);
        self.editor.select_in_utf16(selection);
        point
    }
}

fn moved(marked: &str, motion: Motion) -> String {
    Field::new(marked).move_by(motion)
}

fn deleted(marked: &str, deletion: Deletion) -> String {
    Field::new(marked).delete(deletion)
}

#[test]
fn types() {
    let mut field = Field::new("|");
    assert_eq!(field.insert("a"), "a|");
    assert_eq!(field.insert("é👋"), "aé👋|");
    assert_eq!(field.insert("\n"), "aé👋\n|");
    assert_eq!(field.insert("b"), "aé👋\nb|");
    assert_eq!(Field::new("a|bc|d").insert("x"), "ax|d");
}

#[test]
fn deletes() {
    use Deletion::{Backward, Forward, WordBackward, WordForward};
    assert_eq!(deleted("ab|c", Backward), "a|c");
    assert_eq!(deleted("ab|c", Forward), "ab|");
    assert_eq!(deleted("|ab", Backward), "|ab");
    assert_eq!(deleted("ab|", Forward), "ab|");
    for deletion in [Backward, Forward, WordBackward, WordForward] {
        assert_eq!(deleted("a|bc|d", deletion), "a|d");
        assert_eq!(deleted("|", deletion), "|");
    }
    assert_eq!(deleted("one two|", WordBackward), "one |");
    assert_eq!(deleted("one |two", WordBackward), "|two");
    assert_eq!(deleted("on|e two", WordForward), "on|two");
    assert_eq!(deleted("one |two", WordForward), "one |");
}

#[test]
fn keeps_characters_whole() {
    use Deletion::{Backward, Forward};
    // A family, a flag, and a skin tone.
    for emoji in ["👨‍👩‍👧", "🇮🇹", "👋🏽"] {
        assert_eq!(deleted(&format!("a{emoji}|b"), Backward), "a|b");
        assert_eq!(deleted(&format!("a|{emoji}b"), Forward), "a|b");
        let marked = format!("a{emoji}|b");
        assert_eq!(moved(&marked, Motion::Left), format!("a|{emoji}b"));
    }
    // An accent of its own goes first, but the cursor can't be before it.
    assert_eq!(deleted("e\u{301}|", Backward), "e|");
    assert_eq!(deleted("|e\u{301}", Forward), "|");
    assert_eq!(moved("e\u{301}|", Motion::Left), "|e\u{301}");
}

#[test]
fn moves_the_cursor() {
    assert_eq!(moved("ab|c", Motion::Left), "a|bc");
    assert_eq!(moved("ab|c", Motion::Right), "abc|");
    assert_eq!(moved("|a", Motion::Left), "|a");
    assert_eq!(moved("a|", Motion::Right), "a|");
    assert_eq!(moved("a\n|b", Motion::Left), "a|\nb");
    assert_eq!(moved("a|\nb", Motion::Right), "a\n|b");
    assert_eq!(moved("one two|", Motion::WordLeft), "one |two");
    assert_eq!(moved("|one two", Motion::WordRight), "one| two");
    assert_eq!(moved("one\nt|wo\nsix", Motion::LineStart), "one\n|two\nsix");
    assert_eq!(moved("one\nt|wo\nsix", Motion::LineEnd), "one\ntwo|\nsix");
    assert_eq!(moved("one\nt|wo", Motion::Start), "|one\ntwo");
    assert_eq!(moved("o|ne\ntwo", Motion::End), "one\ntwo|");
    // From a selection it goes to its side.
    assert_eq!(moved("a|bc|d", Motion::Left), "a|bcd");
    assert_eq!(moved("a|bc|d", Motion::Right), "abc|d");
}

#[test]
fn moves_through_lines() {
    let mut field = Field::new("iiii\ni\niiii|\n");
    // It comes back to its column after the shorter line.
    assert_eq!(field.move_by(Motion::Up), "iiii\ni|\niiii\n");
    assert_eq!(field.move_by(Motion::Up), "iiii|\ni\niiii\n");
    assert_eq!(field.move_by(Motion::Up), "|iiii\ni\niiii\n");
    assert_eq!(field.move_by(Motion::Down), "iiii\ni|\niiii\n");
    assert_eq!(field.move_by(Motion::PageDown(40.0)), "iiii\ni\niiii\n|");
    assert_eq!(field.move_by(Motion::PageUp(40.0)), "iiii\ni|\niiii\n");
    // Even if a page is smaller than a line.
    assert_eq!(field.move_by(Motion::PageDown(1.0)), "iiii\ni\niiii|\n");
    assert_eq!(field.move_by(Motion::PageUp(100.0)), "iiii|\ni\niiii\n");
    assert_eq!(field.move_by(Motion::PageDown(1000.0)), "iiii\ni\niiii\n|");
}

#[test]
fn selects_with_the_keyboard() {
    let mut field = Field::new("one two|");
    assert_eq!(field.select_by(Motion::Left), "one tw|o|");
    assert_eq!(field.select_by(Motion::WordLeft), "one |two|");
    assert_eq!(field.select_by(Motion::Start), "|one two|");
    assert_eq!(field.select_by(Motion::Right), "o|ne two|");
    assert_eq!(field.select_by(Motion::End), "one two|");
    field.editor.select_all();
    assert_eq!(field.marked(), "|one two|");
}

#[test]
fn selects_with_the_mouse() {
    let mut field = Field::new("|one two six\nten");
    let points: Vec<_> = (0..=15).map(|index| field.point(index)).collect();
    let editor = &mut field.editor;
    editor.press(points[5], Unit::Character);
    assert_eq!(editor.selection(), 5..5);
    editor.drag(points[1]);
    assert_eq!(editor.selection(), 1..5);
    editor.press_extending(points[7]);
    assert_eq!(editor.selection(), 5..7);

    editor.press(points[5], Unit::Word);
    assert_eq!(editor.selection(), 4..7);
    editor.drag(points[1]);
    assert_eq!(editor.selection(), 0..7);
    editor.drag(points[9]);
    assert_eq!(editor.selection(), 4..11);

    editor.press(points[5], Unit::Paragraph);
    assert_eq!(editor.selection(), 0..11);
    editor.drag(points[13]);
    assert_eq!(editor.selection(), 0..15);

    // Outside, it's the closest.
    editor.press(Point::new(-50.0, -50.0), Unit::Character);
    assert_eq!(editor.selection(), 0..0);
    editor.drag(Point::new(500.0, 500.0));
    assert_eq!(editor.selection(), 0..15);
}

#[test]
fn says_where_the_cursor_is() {
    let y = |marked| {
        let Rect { x0, y0, y1, .. } = Field::new(marked).editor.cursor_rect();
        (x0 == 0.0, f64::midpoint(y0, y1))
    };
    assert_eq!(y("|"), (true, 10.0));
    assert_eq!(y("|a"), (true, 10.0));
    assert_eq!(y("a|"), (false, 10.0));
    assert_eq!(y("a|\n"), (false, 10.0));
    assert_eq!(y("a\n|"), (true, 30.0));
    assert_eq!(y("a\n\n|b"), (true, 50.0));
    assert_eq!(Field::new("|").editor.layout().height(), 20.0);
    assert_eq!(Field::new("a\n|").editor.layout().height(), 40.0);
}

#[test]
fn wrapped_lines_have_two_ends() {
    let mut field = Field::with_width("one two|", 40.0);
    assert_eq!(field.editor.layout().line_count(), 2);
    let y = |field: &Field| field.editor.cursor_rect().center().y;
    assert_eq!(
        (field.move_by(Motion::LineStart), y(&field)),
        ("one |two".into(), 30.0)
    );
    field.move_by(Motion::Up);
    assert_eq!(
        (field.move_by(Motion::LineEnd), y(&field)),
        ("one |two".into(), 10.0)
    );
}

#[test]
fn covers_what_is_selected() {
    let rects = |marked| Field::new(marked).editor.selection_rects();
    assert_eq!(rects("a|b"), []);
    let [first, second, third] = rects("a|b\nc\nd|e")[..] else {
        panic!("expected three areas");
    };
    assert!(first.x0 > 0.0 && first.y0 < 20.0);
    assert!(second.x0 == 0.0 && (20.0..40.0).contains(&second.center().y));
    assert!(third.x0 == 0.0 && (40.0..60.0).contains(&third.center().y));
}

/// The last line is laid out apart then, and the text before it goes on out of view.
#[test]
fn selects_in_text_that_was_cut() {
    let text = "one two three four five";
    let layout = TextContext::default().layout(
        &[Run::text(text, Style::default())],
        Paragraph {
            max_lines: NonZeroUsize::new(2),
            ..Paragraph::default()
        },
        Bounds {
            min_width: 0.0,
            max_width: 60.0,
            min_height: 0.0,
            max_height: f32::INFINITY,
            scale: 1.0,
        },
    );
    // How much fits depends on the system's font.
    let text = layout.text().to_owned();
    assert!(
        text.starts_with("one two three f") && text.ends_with('…'),
        "{text}"
    );
    let length = text.chars().count();
    let mut editor = Editor::new(layout.text().to_owned(), false);
    editor.set_layout(Arc::new(layout));

    let end = editor.text().len();
    editor.press(Point::new(500.0, 1.0), Unit::Character);
    assert_eq!(editor.selection(), 8..8);
    editor.drag(Point::new(500.0, 500.0));
    assert_eq!(editor.selected_text(), &text[8..]);
    assert_eq!(editor.selection_rects().len(), 1);
    editor.press(Point::new(500.0, 1.0), Unit::Word);
    assert!(editor.selection().end <= 8, "{:?}", editor.selection());
    editor.press(Point::new(1.0, 1.0), Unit::Paragraph);
    assert_eq!(editor.selection(), 0..end);
    assert_eq!(editor.selection_rects().len(), 2);

    // Each key goes on by a character, both ways.
    editor.move_by(Motion::Start, false);
    for index in 1..=length {
        editor.move_by(Motion::Right, true);
        assert_eq!(editor.selected_text().chars().count(), index);
    }
    for index in (0..length).rev() {
        editor.move_by(Motion::Left, true);
        assert_eq!(editor.selected_text().chars().count(), index);
    }
    editor.move_by(Motion::Down, true);
    assert_eq!(editor.selection().start, 0);
    assert!(editor.selection().end >= 7);
}

#[test]
fn edits_right_to_left_text() {
    // Its start is on the right.
    assert_eq!(moved("|שלום", Motion::Left), "ש|לום");
    assert_eq!(moved("ש|לום", Motion::Right), "|שלום");
    assert_eq!(moved("ש|לו|ם", Motion::Left), "שלו|ם");
    assert_eq!(deleted("של|ום", Deletion::Backward), "ש|ום");
}

#[test]
fn edits_paragraphs_in_both_directions() {
    // Each is laid out on its own.
    let text = "ab\nשל\ncd";
    let mut field = Field::new(&format!("|{text}"));
    let mut seen = Vec::new();
    loop {
        seen.push(field.editor.selection().start);
        let before = field.marked();
        if field.move_by(Motion::Down) == before {
            break;
        }
    }
    assert_eq!(seen.len(), 4, "{seen:?}");

    assert_eq!(moved("ab|\nשל\ncd", Motion::Right), "ab\n|של\ncd");
    assert_eq!(moved("ab\n|של\ncd", Motion::Right), "ab|\nשל\ncd");
    assert_eq!(moved("ab\nשל|\ncd", Motion::Left), "ab\nשל\n|cd");
    assert_eq!(moved("ab\nשל\n|cd", Motion::Left), "ab\nשל|\ncd");
    assert_eq!(deleted("ab\n|של\ncd", Deletion::Backward), "ab|של\ncd");
    assert_eq!(deleted("ab\nשל|\ncd", Deletion::Forward), "ab\nשל|cd");
    assert_eq!(deleted("ab\n|של\ncd", Deletion::WordBackward), "ab|של\ncd");
    assert_eq!(Field::new("a|b\nשל\nc|d").editor.selection_rects().len(), 3);
    let all = Field::new("|ab\nשל\ncd|");
    assert_eq!(all.editor.selection(), 0..text.len());
}

#[test]
fn keeps_the_cursor_when_the_app_changes_the_text() {
    let changed = |marked: &str, text: &str| {
        let mut field = Field::new(marked);
        field.editor.set_text(text.to_owned());
        field.lay_out();
        field.marked()
    };
    assert_eq!(changed("abc|", "ABC"), "ABC|");
    assert_eq!(changed("ab|c", "abc"), "ab|c");
    assert_eq!(changed("1234|", "1,234"), "1,234|");
    assert_eq!(changed("a|bc", "abcd"), "a|bcd");
    assert_eq!(changed("abc|", ""), "|");
    assert_eq!(changed("aé|", "aè"), "aè|");
}

#[test]
fn shows_what_is_not_finished() {
    let mut field = Field::new("a|bc|d");
    let compose = |field: &mut Field, text: &str, cursor| {
        field.editor.compose(text.to_owned(), cursor);
        field.lay_out();
    };
    compose(&mut field, "かな", Some(3..3));
    // It isn't in the text yet, and is shown instead of what's selected.
    let editor = &field.editor;
    assert_eq!((editor.text(), editor.selection()), ("abcd", 1..3));
    assert_eq!(editor.shown_text(), "aかなd");
    assert_eq!(editor.composition_range(), 1..7);
    assert!(editor.has_cursor() && editor.cursor_index() == 4);
    let expected = Field::new("aか|なd").editor.cursor_rect();
    assert_eq!(editor.cursor_rect(), expected);
    assert_eq!(editor.selection_rects(), []);

    // A part of it can be chosen, and there may be no cursor.
    compose(&mut field, "かな", Some(0..3));
    let expected = Field::new("a|か|なd").editor.selection_rects();
    assert_eq!(field.editor.selection_rects(), expected);
    assert!(!field.editor.has_cursor());
    compose(&mut field, "かな", None);
    assert_eq!(field.editor.selection_rects(), []);
    assert!(!field.editor.has_cursor());

    // Without it, all is as before.
    compose(&mut field, "", None);
    assert_eq!(field.marked(), "a|bc|d");
    assert_eq!(field.editor.shown_text(), "abcd");

    let mut field = Field::new("a|b");
    field.editor.set_secret(true);
    compose(&mut field, "かな", Some(3..3));
    assert_eq!(field.editor.shown_text(), "••••");
    let expected = Field::new("••|••").editor.cursor_rect();
    assert_eq!(field.editor.cursor_rect(), expected);
}

#[test]
fn hides_secrets() {
    let mut field = Field::new("|a👋🏽b");
    field.editor.set_secret(true);
    field.lay_out();
    assert_eq!(field.editor.layout().text(), "•••");
    assert_eq!(field.move_by(Motion::Right), "a|👋🏽b");
    assert_eq!(field.move_by(Motion::Right), "a👋🏽|b");
    assert_eq!(field.delete(Deletion::Backward), "a|b");
    assert_eq!(field.insert("c"), "ac|b");
    assert_eq!(field.editor.layout().text(), "•••");
}

#[test]
fn counts_like_javascript() {
    let mut field = Field::new("a👋|b|");
    assert_eq!(field.editor.selection_in_utf16(), 3..4);
    field.editor.select_in_utf16(1..3);
    assert_eq!(field.marked(), "a|👋|b");
    field.editor.select_in_utf16(1..100);
    assert_eq!(field.marked(), "a|👋b|");
}

#[test]
fn undoes_and_redoes() {
    let mut field = Field::new("|");
    let step = |field: &mut Field, is_undo: bool| {
        let editor = &mut field.editor;
        let changed = if is_undo {
            editor.undo()
        } else {
            editor.redo()
        };
        field.lay_out();
        changed.then(|| field.marked())
    };
    for letter in ["o", "n", "e", " ", "t", "w", "o"] {
        field.insert(letter);
    }
    // By words.
    assert_eq!(step(&mut field, true).unwrap(), "one |");
    assert_eq!(step(&mut field, true).unwrap(), "|");
    assert_eq!(step(&mut field, true), None);
    assert_eq!(step(&mut field, false).unwrap(), "one |");
    assert_eq!(step(&mut field, false).unwrap(), "one two|");
    assert_eq!(step(&mut field, false), None);

    // What's deleted in a row comes back at once, in both directions.
    field.delete(Deletion::Backward);
    field.delete(Deletion::Backward);
    assert_eq!(step(&mut field, true).unwrap(), "one two|");
    field.editor.select_in_utf16(1..1);
    field.delete(Deletion::Forward);
    field.delete(Deletion::Forward);
    // Deleting nothing isn't a change.
    field.editor.select_in_utf16(0..0);
    field.delete(Deletion::Backward);
    assert_eq!(step(&mut field, true).unwrap(), "o|ne two");

    // So does what was replaced, with what was selected.
    field.editor.select_in_utf16(4..7);
    field.insert("s");
    assert_eq!(field.insert("ix"), "one six|");
    assert_eq!(step(&mut field, true).unwrap(), "one |two|");
    // After another change there's nothing to redo.
    field.insert("x");
    assert_eq!(step(&mut field, false), None);
}

#[test]
fn keeps_changes_apart() {
    let undone = |act: fn(&mut Field)| {
        let mut field = Field::new("|");
        field.insert("a");
        act(&mut field);
        field.insert("b");
        field.editor.undo();
        field.editor.text().to_owned()
    };
    assert_eq!(undone(|_| {}), "");
    assert_eq!(undone(|field| drop(field.move_by(Motion::Left))), "a");
    // Even if the cursor comes back.
    let around = |field: &mut Field| {
        field.move_by(Motion::Left);
        field.move_by(Motion::Right);
    };
    assert_eq!(undone(around), "a");
    assert_eq!(undone(|field| field.editor.select_in_utf16(1..1)), "");
    let paste = |field: &mut Field| {
        field.editor.paste("c");
        field.lay_out();
    };
    assert_eq!(undone(paste), "ac");
    // What the app made of it can't be undone.
    let mut field = Field::new("|");
    field.insert("a");
    field.editor.set_text("A".to_owned());
    assert!(!field.editor.undo());
}

#[test]
fn selects_what_assistive_tools_want() {
    let at = |span, character| SpanPosition { span, character };
    let mut field = Field::with_width("one two|", 40.0);
    let select = |field: &mut Field, anchor, focus| {
        let spans = field.editor.layout().spans();
        let is_there = field.editor.select_in(&spans, anchor, focus);
        is_there.then(|| {
            assert_eq!(field.editor.selection_in(&spans), Some((anchor, focus)));
            field.marked()
        })
    };
    assert_eq!(select(&mut field, at(0, 1), at(1, 1)).unwrap(), "o|ne t|wo");
    // Where the line wraps, the cursor stays on the side it was put.
    select(&mut field, at(0, 4), at(0, 4)).unwrap();
    assert_eq!(field.editor.cursor_rect().y0, 0.0);
    select(&mut field, at(1, 0), at(1, 0)).unwrap();
    assert_eq!(field.editor.cursor_rect().y0, 20.0);
    assert_eq!(select(&mut field, at(2, 0), at(2, 0)), None);
    assert_eq!(select(&mut field, at(0, 9), at(0, 0)), None);

    // Before the line break, and after it.
    let mut lines = Field::new("a\n|");
    let spans = lines.editor.layout().spans();
    assert_eq!(
        lines.editor.selection_in(&spans),
        Some((at(1, 0), at(1, 0)))
    );
    assert_eq!(select(&mut lines, at(0, 1), at(0, 1)).unwrap(), "a|\n");

    let empty = Field::new("|");
    let spans = empty.editor.layout().spans();
    assert_eq!(
        empty.editor.selection_in(&spans),
        Some((at(0, 0), at(0, 0)))
    );

    // Each bullet stands for a character.
    let mut secret = Field::new("a👨‍👩‍👧b|");
    secret.editor.set_secret(true);
    secret.lay_out();
    assert_eq!(select(&mut secret, at(0, 1), at(0, 2)).unwrap(), "a|👨‍👩‍👧|b");

    // What an input method hasn't finished is there as well.
    let mut composed = Field::new("ab|");
    composed.editor.compose("cd".to_owned(), Some(1..1));
    composed.lay_out();
    let spans = composed.editor.layout().spans();
    assert_eq!(
        composed.editor.selection_in(&spans),
        Some((at(0, 3), at(0, 3)))
    );
}
