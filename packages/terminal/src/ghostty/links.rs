//! Finds links: those that programs mark, and addresses in the text.

use super::{Terminal, bindings::*, encoded};
use crate::addresses;

/// How many rows of a line are looked at on each side of the mouse.
const MAX_ROWS: u32 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub address: String,
    /// Where it starts, as the row in the history and the screen, and the column.
    pub start: (u32, u16),
    /// Its last cell.
    pub end: (u32, u16),
}

impl Terminal {
    /// The link at a cell on the screen.
    pub fn link_at(&self, column: u16, row: u16) -> Option<Link> {
        let row = u32::try_from(self.viewport().offset).ok()? + u32::from(row);
        let here = (row, column);
        let (first, last) = self.line_around(row)?;
        let columns = self.size().columns;
        let marked = |(row, column): (u32, u16)| self.marked_link(column, row);
        if let Some(address) = marked(here) {
            let is_same = |cell| marked(cell).as_ref() == Some(&address);
            let before = (first..=row)
                .rev()
                .flat_map(|row| (0..columns).rev().map(move |column| (row, column)))
                .skip_while(|cell| *cell > here);
            let start = before.take_while(|cell| is_same(*cell)).last()?;
            let after = (row..=last)
                .flat_map(|row| (0..columns).map(move |column| (row, column)))
                .skip_while(|cell| *cell < here);
            let end = after.take_while(|cell| is_same(*cell)).last()?;
            return Some(Link {
                address,
                start,
                end,
            });
        }

        // Where each byte of the text is.
        let (mut text, mut cells) = (String::new(), Vec::new());
        for row in first..=last {
            for column in 0..columns {
                let Some(letter) = self.letter(column, row) else {
                    continue;
                };
                text.push(letter);
                cells.resize(text.len(), (row, column));
            }
        }
        addresses::find(&text)
            .into_iter()
            .map(|range| (cells[range.start], cells[range.end - 1], range))
            .find(|(start, end, _)| (*start..=*end).contains(&here))
            .map(|(start, end, range)| Link {
                address: text[range].to_owned(),
                start,
                end,
            })
    }

    /// The rows that a long line is in.
    fn line_around(&self, row: u32) -> Option<(u32, u32)> {
        let has = |row, data| {
            let cell = self.grid_ref(GHOSTTY_POINT_TAG_SCREEN, 0, row)?;
            let (mut raw, mut value): (GhosttyRow, bool) = (0, false);
            // SAFETY: the cell is from now, and the value's type is the data's.
            let is_there = unsafe {
                ghostty_grid_ref_row(&cell, &mut raw) == GHOSTTY_SUCCESS
                    && ghostty_row_get(raw, data, (&raw mut value).cast()) == GHOSTTY_SUCCESS
            };
            Some(is_there && value)
        };
        let (mut first, mut last) = (row, row);
        while first > 0 && row - first < MAX_ROWS && has(first, GHOSTTY_ROW_DATA_WRAP_CONTINUATION)?
        {
            first -= 1;
        }
        while last - row < MAX_ROWS && has(last, GHOSTTY_ROW_DATA_WRAP)? {
            last += 1;
        }
        Some((first, last))
    }

    /// None for the second half of a wide one. Empty cells are like spaces.
    pub fn letter(&self, column: u16, row: u32) -> Option<char> {
        let cell = self.grid_ref(GHOSTTY_POINT_TAG_SCREEN, column, row)?;
        let mut raw: GhosttyCell = 0;
        let (mut wide, mut letter) = (GHOSTTY_CELL_WIDE_NARROW, 0_u32);
        // SAFETY: the cell is from now, and these are the types of what's asked for.
        unsafe {
            ghostty_grid_ref_cell(&cell, &mut raw);
            ghostty_cell_get(raw, GHOSTTY_CELL_DATA_WIDE, (&raw mut wide).cast());
            ghostty_cell_get(raw, GHOSTTY_CELL_DATA_CODEPOINT, (&raw mut letter).cast());
        }
        if matches!(
            wide,
            GHOSTTY_CELL_WIDE_SPACER_TAIL | GHOSTTY_CELL_WIDE_SPACER_HEAD
        ) {
            return None;
        }
        Some(
            char::from_u32(letter)
                .filter(|letter| *letter != '\0')
                .unwrap_or(' '),
        )
    }

    fn marked_link(&self, column: u16, row: u32) -> Option<String> {
        let cell = self.grid_ref(GHOSTTY_POINT_TAG_SCREEN, column, row)?;
        let address = encoded(|buffer, length, written| {
            // SAFETY: the cell is from now, and the buffer as long as it says.
            unsafe { ghostty_grid_ref_hyperlink_uri(&cell, buffer, length, written) }
        });
        String::from_utf8(address)
            .ok()
            .filter(|address| !address.is_empty())
    }
}
