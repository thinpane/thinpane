//! Cuts text that has more lines than it may.

use std::ops::Range;

use parley::{BaseDirection, Layout, Line};

use crate::{Breaks, Ellipsize, Paint, Paragraph, Part, Piece, TextContext, break_lines};

const ELLIPSIS: &str = "…";

/// A way to cut a line: what's between two positions in the text is left out.
#[derive(Clone, Copy)]
struct Cut {
    start: usize,
    end: usize,
    /// How wide what's kept is, roughly: letters next to a cut can change.
    width: f32,
}

/// A line with as much of the text as fits.
pub struct LastLine {
    pub text: String,
    pub layout: Layout<Paint>,
}

impl TextContext {
    /// Makes the last line of a text that has been broken into more lines than
    /// it may have. `line` is that line's part and its index there, and the text has no
    /// blank space at its end.
    pub(crate) fn cut(
        &mut self,
        pieces: &[Piece],
        text: &str,
        parts: &[Part],
        line: (usize, usize),
        paragraph: &Paragraph,
        max_width: f32,
    ) -> LastLine {
        let ellipsize = paragraph.ellipsize;
        let Part { start, layout } = &parts[line.0];
        let range = start + layout.get(line.1).unwrap().text_range().start..text.len();
        let direction = if layout.is_rtl() {
            BaseDirection::Rtl
        } else {
            BaseDirection::Ltr
        };
        let cuts = cuts(parts, line, range.clone(), ellipsize, max_width);
        let mut make = |kept: usize| {
            let Cut { start, end, .. } = cuts[kept];
            let pieces = line_pieces(pieces, text, &range, start..end, ellipsize);
            let text: String = pieces.iter().map(|piece| piece.text).collect();
            let mut layout = self.shape(&pieces, &text, direction, paragraph.line_break);
            break_lines(&mut layout, Breaks::Never, f32::MAX);
            LastLine { text, layout }
        };
        if ellipsize == Ellipsize::Clip {
            return make(cuts.len() - 1);
        }

        // Start from a guess, and correct it with what the line really measures.
        let fits = |line: &LastLine| line.layout.width() <= max_width;
        let ellipsis = make(0);
        let room = max_width - ellipsis.layout.width();
        let mut kept = cuts.partition_point(|cut| cut.width <= room).max(1) - 1;
        let mut line = make(kept);
        if fits(&line) {
            while kept + 1 < cuts.len() {
                let longer = make(kept + 1);
                if !fits(&longer) {
                    break;
                }
                kept += 1;
                line = longer;
            }
        } else {
            while kept > 0 && !fits(&line) {
                kept -= 1;
                line = make(kept);
            }
        }
        line
    }
}

/// The ways to cut a line, from keeping nothing to keeping just too much. Each
/// keeps one more character than the one before, as people see characters.
///
/// The order doesn't depend on the width, so that a line is cut in the same
/// place when it's laid out again in the width it measured.
fn cuts(
    parts: &[Part],
    line: (usize, usize),
    range: Range<usize>,
    ellipsize: Ellipsize,
    max_width: f32,
) -> Vec<Cut> {
    // The line ends at the first line break, and what's kept of the text's end
    // starts after the last one. Both are in a single part.
    let mut from_start = lines(&parts[line.0], line.1)
        .flat_map(|(start, line)| characters(start, &line))
        .take_while(|character| !character.breaks_line && character.range.start < range.end)
        .peekable();
    let end = parts
        .iter()
        .rposition(|part| part.start < range.end)
        .unwrap();
    let first = if end == line.0 { line.1 } else { 0 };
    let mut from_end = lines(&parts[end], first)
        .rev()
        .flat_map(|(start, line)| characters(start, &line).into_iter().rev())
        .skip_while(|character| character.range.start >= range.end)
        .take_while(|character| !character.breaks_line)
        .peekable();

    let mut cut = Cut {
        start: range.start,
        end: range.end,
        width: 0.0,
    };
    let mut cuts = vec![cut];
    let (mut start_width, mut end_width) = (0.0, 0.0);
    while cut.width <= max_width {
        let at_start = match ellipsize {
            Ellipsize::Tail | Ellipsize::Clip => true,
            Ellipsize::Head => false,
            Ellipsize::Middle => {
                from_end.peek().is_none()
                    || (from_start.peek().is_some() && start_width <= end_width)
            }
        };
        let next = if at_start {
            from_start.next()
        } else {
            from_end.next()
        };
        let Some(Character { range, advance, .. }) = next else {
            break;
        };
        if at_start {
            cut.start = range.end;
            start_width += advance;
        } else {
            cut.end = range.start;
            end_width += advance;
        }
        if cut.start > cut.end {
            break;
        }
        cut.width = start_width + end_width;
        cuts.push(cut);
    }
    cuts
}

/// The lines of a part from an index on, and where it starts.
fn lines(part: &Part, first: usize) -> impl DoubleEndedIterator<Item = (usize, Line<'_, Paint>)> {
    let Part { start, layout } = part;
    (first..layout.len()).filter_map(|index| Some((*start, layout.get(index)?)))
}

struct Character {
    range: Range<usize>,
    advance: f32,
    breaks_line: bool,
}

/// A line's characters, in the order of the text. The part it's in starts at `start`.
fn characters(start: usize, line: &Line<Paint>) -> Vec<Character> {
    let mut characters: Vec<_> = line
        .runs()
        .flat_map(|run| {
            run.clusters()
                .map(|cluster| Character {
                    range: start + cluster.text_range().start..start + cluster.text_range().end,
                    advance: cluster.advance(),
                    breaks_line: cluster.is_hard_line_break(),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    characters.sort_by_key(|character| character.range.start);
    characters
}

/// The parts of a line around a cut, with an ellipsis in the style of the text
/// next to it.
fn line_pieces<'a>(
    pieces: &[Piece<'a>],
    text: &str,
    line: &Range<usize>,
    cut: Range<usize>,
    ellipsize: Ellipsize,
) -> Vec<Piece<'a>> {
    let before = slice(pieces, line.start..cut.start);
    if ellipsize == Ellipsize::Clip {
        return before;
    }
    let after = slice(pieces, cut.end..line.end);
    let next_to_cut = before.last().or(after.first()).copied();
    let next_to_cut = next_to_cut.unwrap_or_else(|| slice(pieces, line.clone()).swap_remove(0));

    // There's no space around the ellipsis.
    let before = text[line.start..cut.start].trim_end().len();
    let after = text[cut.end..line.end].trim_start().len();
    let mut kept = slice(pieces, line.start..line.start + before);
    kept.push(Piece {
        text: ELLIPSIS,
        view: None,
        ..next_to_cut
    });
    kept.extend(slice(pieces, line.end - after..line.end));
    kept
}

/// The pieces in a range of the text.
pub fn slice<'a>(pieces: &[Piece<'a>], range: Range<usize>) -> Vec<Piece<'a>> {
    let mut offset = 0;
    pieces
        .iter()
        .filter_map(|piece| {
            let start = range.start.saturating_sub(offset);
            let end = range.end.saturating_sub(offset).min(piece.text.len());
            offset += piece.text.len();
            (start < end).then(|| Piece {
                text: &piece.text[start..end],
                ..*piece
            })
        })
        .collect()
}
