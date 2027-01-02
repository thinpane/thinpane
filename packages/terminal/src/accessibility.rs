//! What screen readers and `thinpane drive` read.

use thinpane_native::{
    ShownText,
    kurbo::Rect,
    text::{Character, Span, SpanPosition},
};

use crate::ghostty::Screen;

/// How many characters a part of a line can have.
const MAX_CHARACTERS: usize = 255;

/// Where the cells are, in logical pixels.
pub struct Place {
    pub cell_width: f64,
    pub cell_height: f64,
    pub row_offset: f64,
}

/// All that's on the screen, up to the last row that isn't empty or has the cursor.
pub fn describe(screen: &mut Screen, place: Place) -> ShownText {
    let colors = screen.colors();
    let cursor = screen.cursor();
    let (_, count) = screen.size();
    let mut rows: Vec<(String, Vec<Character>)> = Vec::new();
    // Which character the cursor is on.
    let mut cursor_index = 0;
    screen.for_each_row(|row, cells| {
        if row.index < 0 || row.index >= i32::from(count) {
            return;
        }
        let mut letters = String::new();
        let cells = cells.read(&mut letters, &colors.palette);
        let (mut text, mut characters) = (String::new(), Vec::new());
        let width = place.cell_width as f32;
        let mut was_word = false;
        let mut add = |text: &mut String, letters: &str, column: u16, columns: u16| {
            let is_word = letters.chars().any(|letter| !letter.is_whitespace());
            text.push_str(letters);
            characters.push(Character {
                length: letters.len() as u8,
                position: f32::from(column) * width,
                width: f32::from(columns) * width,
                starts_word: is_word && !was_word,
            });
            was_word = is_word;
        };
        let here = cursor.filter(|cursor| i32::from(cursor.row) == row.index);
        let last_text = cells
            .iter()
            .filter(|cell| !letters[cell.start..cell.end].trim_ascii().is_empty())
            .map(|cell| cell.column + cell.columns())
            .max();
        let end = last_text.max(here.map(|cursor| cursor.column)).unwrap_or(0);
        let mut next = 0;
        for cell in cells.iter().filter(|cell| cell.column < end) {
            for column in next..cell.column {
                add(&mut text, " ", column, 1);
            }
            let letters = &letters[cell.start..cell.end];
            let letters = if letters.is_empty() { " " } else { letters };
            add(&mut text, letters, cell.column, cell.columns());
            next = cell.column + cell.columns();
        }
        for column in next..end {
            add(&mut text, " ", column, 1);
        }
        if let Some(cursor) = here {
            let column = f32::from(cursor.column) * width;
            cursor_index = characters
                .iter()
                .take_while(|character| character.position < column)
                .count();
        }
        rows.push((text, characters));
    });
    let used = rows.iter().rposition(|(text, _)| !text.is_empty());
    let used = used.max(cursor.map(|cursor| usize::from(cursor.row)));
    rows.truncate(used.map_or(0, |last| last + 1));

    let mut shown = ShownText::default();
    let last = rows.len().saturating_sub(1);
    for (index, (text, mut characters)) in rows.into_iter().enumerate() {
        let mut from = shown.text.len();
        shown.text.push_str(&text);
        if index < last {
            shown.text.push('\n');
            let end = characters
                .last()
                .map_or(0.0, |character| character.position + character.width);
            characters.push(Character {
                length: 1,
                position: end,
                width: 0.0,
                starts_word: false,
            });
        }
        let top = index as f64 * place.cell_height - place.row_offset;
        let has_cursor = cursor.is_some_and(|cursor| usize::from(cursor.row) == index);
        let first_span = shown.spans.len();
        // An empty one at the end has a span too.
        let parts = characters.chunks(MAX_CHARACTERS).map(<[Character]>::to_vec);
        let parts: Vec<_> = parts.collect();
        for mut part in if parts.is_empty() {
            vec![Vec::new()]
        } else {
            parts
        } {
            let start = part.first().map_or(0.0, |character| character.position);
            let end = part
                .last()
                .map_or(0.0, |character| character.position + character.width);
            for character in &mut part {
                character.position -= start;
            }
            let length: usize = part.iter().map(|each| usize::from(each.length)).sum();
            shown.spans.push(Span {
                range: from..from + length,
                line: index,
                area: Rect::new(start.into(), top, end.into(), top + place.cell_height),
                is_rtl: false,
                characters: part,
            });
            from += length;
        }
        if has_cursor {
            shown.cursor = Some(SpanPosition {
                span: first_span + cursor_index / MAX_CHARACTERS,
                character: cursor_index % MAX_CHARACTERS,
            });
        }
    }
    shown
}
