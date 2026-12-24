//! Cuts text that has more lines than it may.

use std::ops::Range;

use parley::{BaseDirection, Layout, Line};
use peniko::Brush;

use crate::{Breaks, Ellipsize, Run, TextContext, break_lines};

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
    pub layout: Layout<Brush>,
}

impl TextContext {
    /// Makes the last line of a text that has been broken into more lines than
    /// it may have. `line` is that line's index, and the text has no blank space
    /// at its end.
    pub(crate) fn cut(
        &mut self,
        runs: &[Run],
        text: &str,
        layout: &Layout<Brush>,
        line: usize,
        ellipsize: Ellipsize,
        max_width: f32,
    ) -> LastLine {
        let range = layout.get(line).unwrap().text_range().start..text.len();
        let direction = if layout.is_rtl() {
            BaseDirection::Rtl
        } else {
            BaseDirection::Ltr
        };
        let cuts = cuts(layout, line, range.clone(), ellipsize, max_width);
        let mut make = |kept: usize| {
            let Cut { start, end, .. } = cuts[kept];
            let runs = line_runs(runs, text, &range, start..end, ellipsize);
            let text: String = runs.iter().map(|run| run.text).collect();
            let mut layout = self.shape(&runs, &text, direction);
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
    layout: &Layout<Brush>,
    line: usize,
    range: Range<usize>,
    ellipsize: Ellipsize,
    max_width: f32,
) -> Vec<Cut> {
    let lines = (line..layout.len()).filter_map(|index| layout.get(index));
    // The line ends at the first line break, and what's kept of the text's end
    // starts after the last one.
    let mut from_start = lines
        .clone()
        .flat_map(|line| characters(&line))
        .take_while(|character| !character.breaks_line && character.range.start < range.end)
        .peekable();
    let mut from_end = lines
        .rev()
        .flat_map(|line| characters(&line).into_iter().rev())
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

struct Character {
    range: Range<usize>,
    advance: f32,
    breaks_line: bool,
}

/// A line's characters, in the order of the text.
fn characters(line: &Line<Brush>) -> Vec<Character> {
    let mut characters: Vec<_> = line
        .runs()
        .flat_map(|run| {
            run.clusters()
                .map(|cluster| Character {
                    range: cluster.text_range(),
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
fn line_runs<'a>(
    runs: &[Run<'a>],
    text: &str,
    line: &Range<usize>,
    cut: Range<usize>,
    ellipsize: Ellipsize,
) -> Vec<Run<'a>> {
    let before = slice(runs, line.start..cut.start);
    if ellipsize == Ellipsize::Clip {
        return before;
    }
    let after = slice(runs, cut.end..line.end);
    let next_to_cut = before.last().or(after.first()).cloned();
    let next_to_cut = next_to_cut.unwrap_or_else(|| slice(runs, line.clone()).swap_remove(0));

    // There's no space around the ellipsis.
    let before = text[line.start..cut.start].trim_end().len();
    let after = text[cut.end..line.end].trim_start().len();
    let mut kept = slice(runs, line.start..line.start + before);
    kept.push(Run {
        text: ELLIPSIS,
        ..next_to_cut
    });
    kept.extend(slice(runs, line.end - after..line.end));
    kept
}

/// The runs in a range of the text.
fn slice<'a>(runs: &[Run<'a>], range: Range<usize>) -> Vec<Run<'a>> {
    let mut offset = 0;
    runs.iter()
        .filter_map(|run| {
            let start = range.start.saturating_sub(offset);
            let end = range.end.saturating_sub(offset).min(run.text.len());
            offset += run.text.len();
            (start < end).then(|| Run {
                text: &run.text[start..end],
                style: run.style.clone(),
            })
        })
        .collect()
}
