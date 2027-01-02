//! What's shown, copied from the terminal so that it can go on while that's drawn.

use std::{ffi::c_void, ptr};

use super::{Rgb, Terminal, bindings::*, check};

/// How many bytes of a cell's letters are shown. Programs can put any number of accents on one.
const MAX_CELL_BYTES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Bar,
    Block,
    Underline,
    Hollow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub column: u16,
    pub row: u16,
    pub shape: CursorShape,
    pub blinks: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

/// A cell that has something in it, or a color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub column: u16,
    /// Takes two columns.
    pub is_wide: bool,
    /// Where its letters are in the row's text.
    pub start: usize,
    pub end: usize,
    pub text_color: Option<Rgb>,
    pub background: Option<Rgb>,
    pub underline_color: Option<Rgb>,
    pub underline: Underline,
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_faint: bool,
    pub is_inverse: bool,
    pub is_invisible: bool,
    pub is_struck: bool,
    pub has_overline: bool,
}

impl Cell {
    pub fn columns(&self) -> u16 {
        if self.is_wide { 2 } else { 1 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    /// The same as long as it's the same row, wherever it is.
    pub id: [u64; 2],
    /// From the first one on the screen. There can be one more below.
    pub index: i32,
    /// Whether it changed since the last time.
    pub is_dirty: bool,
    /// The first and the last column that are selected.
    pub selection: Option<(u16, u16)>,
}

/// Its colors now, which programs can change.
pub type ScreenColors = GhosttyRenderStateColors;

pub struct Screen {
    raw: GhosttyRenderState,
    rows: GhosttyRenderStateRowIterator,
    cells: GhosttyRenderStateRowCells,
}

// SAFETY: Ghostty's objects aren't tied to a thread.
unsafe impl Send for Screen {}

impl Screen {
    pub fn new() -> Self {
        let mut this = Self {
            raw: ptr::null_mut(),
            rows: ptr::null_mut(),
            cells: ptr::null_mut(),
        };
        // A part of it is seen while scrolling.
        let overscan = GhosttyRenderStateOverscan { above: 0, below: 1 };
        let overscan: *const GhosttyRenderStateOverscan = &overscan;
        // SAFETY: the pointers are valid, and that's the type of the option.
        unsafe {
            check(ghostty_render_state_new(ptr::null(), &mut this.raw));
            check(ghostty_render_state_row_iterator_new(
                ptr::null(),
                &mut this.rows,
            ));
            check(ghostty_render_state_row_cells_new(
                ptr::null(),
                &mut this.cells,
            ));
            check(ghostty_render_state_set(
                this.raw,
                GHOSTTY_RENDER_STATE_OPT_OVERSCAN,
                overscan.cast(),
            ));
        }
        this
    }

    pub(super) fn update_from(&mut self, terminal: GhosttyTerminal) {
        // SAFETY: both are there.
        check(unsafe { ghostty_render_state_update(self.raw, terminal) });
    }

    /// Copies what changed. [`Self::end_update`] has to come next, which doesn't need the terminal.
    pub fn begin_update(&mut self, terminal: &Terminal) {
        // SAFETY: both are there.
        check(unsafe { ghostty_render_state_begin_update(self.raw, terminal.raw) });
    }

    pub fn end_update(&mut self) {
        // SAFETY: it's there.
        check(unsafe { ghostty_render_state_end_update(self.raw) });
    }

    /// Has to be called once all of it is drawn.
    pub fn clean(&mut self) {
        // SAFETY: it's there.
        check(unsafe { ghostty_render_state_clean(self.raw) });
    }

    /// The same as [`Terminal::get`].
    fn get<T>(&self, data: GhosttyRenderStateData, mut value: T) -> Option<T> {
        let out: *mut T = &mut value;
        // SAFETY: that's where it's written to.
        let result = unsafe { ghostty_render_state_get(self.raw, data, out.cast()) };
        (result == GHOSTTY_SUCCESS).then_some(value)
    }

    pub fn size(&self) -> (u16, u16) {
        (
            self.get(GHOSTTY_RENDER_STATE_DATA_COLS, 0).unwrap_or(0),
            self.get(GHOSTTY_RENDER_STATE_DATA_ROWS, 0).unwrap_or(0),
        )
    }

    /// Whether everything has to be drawn again, as the colors or the size changed.
    pub fn is_all_dirty(&self) -> bool {
        self.get(
            GHOSTTY_RENDER_STATE_DATA_DIRTY,
            GHOSTTY_RENDER_STATE_DIRTY_FULL,
        ) == Some(GHOSTTY_RENDER_STATE_DIRTY_FULL)
    }

    pub fn colors(&self) -> ScreenColors {
        let black = Rgb::default();
        let colors = ScreenColors {
            size: size_of::<ScreenColors>(),
            background: black,
            foreground: black,
            cursor: black,
            cursor_has_value: false,
            palette: [black; 256],
        };
        self.get(GHOSTTY_RENDER_STATE_DATA_COLORS, colors)
            .expect("there are always colors")
    }

    /// None if it's hidden, or further down than what's shown.
    pub fn cursor(&self) -> Option<Cursor> {
        let cursor = GhosttyRenderStateCursor {
            size: size_of::<GhosttyRenderStateCursor>(),
            viewport_has_value: false,
            viewport_x: 0,
            viewport_y: 0,
            wide_tail: false,
            visible: false,
            blinking: false,
            password_input: false,
            visual_style: GHOSTTY_CURSOR_STYLE_BLOCK,
        };
        let cursor = self.get(GHOSTTY_RENDER_STATE_DATA_CURSOR, cursor)?;
        (cursor.visible && cursor.viewport_has_value).then(|| Cursor {
            column: cursor.viewport_x - u16::from(cursor.wide_tail),
            row: cursor.viewport_y,
            shape: match cursor.visual_style {
                GHOSTTY_CURSOR_STYLE_BAR => CursorShape::Bar,
                GHOSTTY_CURSOR_STYLE_UNDERLINE => CursorShape::Underline,
                GHOSTTY_CURSOR_STYLE_BLOCK_HOLLOW => CursorShape::Hollow,
                _ => CursorShape::Block,
            },
            blinks: cursor.blinking,
        })
    }

    /// Calls a function with each row, from top to bottom. That can read its cells.
    pub fn for_each_row(&mut self, mut then: impl FnMut(&Row, &mut Cells)) {
        let rows: *mut GhosttyRenderStateRowIterator = &mut self.rows;
        // SAFETY: the iterator is given the rows of this state, which doesn't change meanwhile, and
        // these are the types of what's asked for.
        unsafe {
            check(ghostty_render_state_get(
                self.raw,
                GHOSTTY_RENDER_STATE_DATA_ROW_ITERATOR,
                rows.cast(),
            ));
            while ghostty_render_state_row_iterator_next(self.rows) {
                let get = |data, out: *mut c_void| {
                    ghostty_render_state_row_get(self.rows, data, out) == GHOSTTY_SUCCESS
                };
                let mut row = Row::default();
                let mut id = GhosttyRenderStateRowId { bits: [0; 2] };
                let mut selection = GhosttyRenderStateRowSelection {
                    size: size_of::<GhosttyRenderStateRowSelection>(),
                    start_x: 0,
                    end_x: 0,
                };
                get(
                    GHOSTTY_RENDER_STATE_ROW_DATA_ID,
                    (&raw mut id).cast::<c_void>(),
                );
                get(
                    GHOSTTY_RENDER_STATE_ROW_DATA_VIEWPORT_Y,
                    (&raw mut row.index).cast(),
                );
                get(
                    GHOSTTY_RENDER_STATE_ROW_DATA_DIRTY,
                    (&raw mut row.is_dirty).cast(),
                );
                let is_selected = get(
                    GHOSTTY_RENDER_STATE_ROW_DATA_SELECTION,
                    (&raw mut selection).cast(),
                );
                row.id = id.bits;
                row.selection = is_selected.then_some((selection.start_x, selection.end_x));
                then(
                    &row,
                    &mut Cells {
                        rows: self.rows,
                        cells: &mut self.cells,
                    },
                );
            }
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: nothing else has them.
        unsafe {
            ghostty_render_state_row_cells_free(self.cells);
            ghostty_render_state_row_iterator_free(self.rows);
            ghostty_render_state_free(self.raw);
        }
    }
}

/// Those of a row.
pub struct Cells<'a> {
    rows: GhosttyRenderStateRowIterator,
    cells: &'a mut GhosttyRenderStateRowCells,
}

impl Cells<'_> {
    /// Adds their letters to a text, and returns those that have something to draw.
    pub fn read(&mut self, text: &mut String, palette: &[Rgb; 256]) -> Vec<Cell> {
        let mut found = Vec::new();
        // SAFETY: the row is from the state that's read now, and these are the types of what's
        // asked for.
        unsafe {
            check(ghostty_render_state_row_get(
                self.rows,
                GHOSTTY_RENDER_STATE_ROW_DATA_CELLS,
                ptr::from_mut(self.cells).cast(),
            ));
            let cells = *self.cells;
            let get = |data, out: *mut c_void| {
                ghostty_render_state_row_cells_get(cells, data, out) == GHOSTTY_SUCCESS
            };
            let mut column = 0;
            while ghostty_render_state_row_cells_next(cells) {
                let mut raw: GhosttyCell = 0;
                get(
                    GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_RAW,
                    (&raw mut raw).cast(),
                );
                if let Some(cell) = read_cell(raw, column, text, palette, &get) {
                    found.push(cell);
                }
                column += 1;
            }
        }
        found
    }
}

/// # Safety
///
/// `get` has to be for the cell that `raw` is.
unsafe fn read_cell(
    raw: GhosttyCell,
    column: u16,
    text: &mut String,
    palette: &[Rgb; 256],
    get: &impl Fn(GhosttyRenderStateRowCellsData, *mut c_void) -> bool,
) -> Option<Cell> {
    if raw == 0 {
        return None;
    }
    let of_raw = |data, out: *mut c_void| {
        // SAFETY: these are the types of what's asked for.
        check(unsafe { ghostty_cell_get(raw, data, out) });
    };
    let mut wide: GhosttyCellWide = GHOSTTY_CELL_WIDE_NARROW;
    let (mut has_text, mut is_styled) = (false, false);
    of_raw(GHOSTTY_CELL_DATA_WIDE, (&raw mut wide).cast());
    of_raw(GHOSTTY_CELL_DATA_HAS_TEXT, (&raw mut has_text).cast());
    of_raw(GHOSTTY_CELL_DATA_HAS_STYLING, (&raw mut is_styled).cast());
    if wide == GHOSTTY_CELL_WIDE_SPACER_TAIL {
        return None;
    }

    let start = text.len();
    if has_text {
        let mut tag: GhosttyCellContentTag = GHOSTTY_CELL_CONTENT_CODEPOINT;
        of_raw(GHOSTTY_CELL_DATA_CONTENT_TAG, (&raw mut tag).cast());
        if tag == GHOSTTY_CELL_CONTENT_CODEPOINT {
            let mut letter = 0_u32;
            of_raw(GHOSTTY_CELL_DATA_CODEPOINT, (&raw mut letter).cast());
            text.extend(char::from_u32(letter));
        } else {
            let mut letters = [0; MAX_CELL_BYTES / 4];
            let mut buffer = GhosttyCodepointBuffer {
                ptr: letters.as_mut_ptr(),
                cap: letters.len(),
                len: 0,
            };
            // Without those that are too many.
            get(
                GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_GRAPHEMES_BUF,
                (&raw mut buffer).cast(),
            );
            let count = buffer.len.min(letters.len());
            text.extend(letters[..count].iter().copied().filter_map(char::from_u32));
        }
    }
    let color = |data| {
        let mut color = Rgb::default();
        get(data, (&raw mut color).cast()).then_some(color)
    };
    let mut cell = Cell {
        column,
        is_wide: wide == GHOSTTY_CELL_WIDE_WIDE,
        start,
        end: text.len(),
        text_color: None,
        // A cell can have one without a style.
        background: color(GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_BG_COLOR),
        underline_color: None,
        underline: Underline::None,
        is_bold: false,
        is_italic: false,
        is_faint: false,
        is_inverse: false,
        is_invisible: false,
        is_struck: false,
        has_overline: false,
    };
    if is_styled {
        cell.text_color = color(GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_FG_COLOR);
        // SAFETY: zeros are a style without anything.
        let mut style: GhosttyStyle = unsafe { std::mem::zeroed() };
        get(
            GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_STYLE,
            (&raw mut style).cast(),
        );
        // As in Ghostty's `style.h`.
        let has = |bit: u16| style.flags & (1 << bit) != 0;
        cell.is_bold = has(0);
        cell.is_italic = has(1);
        cell.is_faint = has(2);
        cell.is_inverse = has(4);
        cell.is_invisible = has(5);
        cell.is_struck = has(6);
        cell.has_overline = has(7);
        cell.underline = match (style.flags >> 8) & 7 {
            1 => Underline::Single,
            2 => Underline::Double,
            3 => Underline::Curly,
            4 => Underline::Dotted,
            5 => Underline::Dashed,
            _ => Underline::None,
        };
        cell.underline_color = match GhosttyStyleColorTag::from(style.underline_color.tag) {
            // SAFETY: the tag says which one it is.
            GHOSTTY_STYLE_COLOR_RGB => Some(unsafe { style.underline_color.value.rgb }),
            // SAFETY: the same.
            GHOSTTY_STYLE_COLOR_PALETTE => {
                Some(palette[usize::from(unsafe { style.underline_color.value.palette })])
            }
            _ => None,
        };
    }
    Some(cell)
}
