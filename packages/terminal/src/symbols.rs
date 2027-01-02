//! Draws the characters that have to join with those around them: boxes, blocks, and the arrows of
//! prompts. Fonts leave gaps, as their letters aren't as high as the cells. How lines meet is as in
//! Ghostty.

use thinpane_native::kurbo::{BezPath, Point, Rect};

/// A part of one, in whole physical pixels where that's possible.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// How opaque it is comes second.
    Fill(Rect, f32),
    Path(BezPath),
    /// A line, and how thick it is.
    Line(BezPath, f64),
}

/// Lines from the middle to each side: up, right, down and left. They're missing (0), light (1),
/// heavy (2) or double (3). From U+2500 on. Those with dashes, arcs and diagonals are zero.
const LINES: &str = "\
    0101 0202 1010 2020 0000 0000 0000 0000 0000 0000 0000 0000 0110 0210 0120 0220 \
    0011 0012 0021 0022 1100 1200 2100 2200 1001 1002 2001 2002 1110 1210 2110 1120 \
    2120 2210 1220 2220 1011 1012 2011 1021 2021 2012 1022 2022 0111 0112 0211 0212 \
    0121 0122 0221 0222 1101 1102 1201 1202 2101 2102 2201 2202 1111 1112 1211 1212 \
    2111 1121 2121 2112 2211 1122 1221 2212 1222 2122 2221 2222 0000 0000 0000 0000 \
    0303 3030 0310 0130 0330 0013 0031 0033 1300 3100 3300 1003 3001 3003 1310 3130 \
    3330 1013 3031 3033 0313 0131 0333 1303 3101 3303 1313 3131 3333 0000 0000 0000 \
    0000 0000 0000 0000 0001 1000 0100 0010 0002 2000 0200 0020 0201 1020 0102 2010";

/// The cell's size, and how thick a light line is, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub width: f64,
    pub height: f64,
    pub line: f64,
}

/// None if the font draws it.
pub fn parts(letter: char, cell: Cell) -> Option<Vec<Part>> {
    let code = u32::from(letter);
    Some(match code {
        0x2500..=0x257f => cell.lines(code),
        0x2580..=0x259f => cell.block(code),
        0x2800..=0x28ff => cell.braille(code - 0x2800),
        0xe0b0..=0xe0b3 => cell.arrow(code),
        0x1fb00..=0x1fb3b => cell.sextant(code - 0x1fb00),
        _ => return None,
    })
}

impl Cell {
    fn lines(self, code: u32) -> Vec<Part> {
        let Self {
            width,
            height,
            line,
        } = self;
        match code {
            0x2504 => return self.dashes(3, line, false),
            0x2505 => return self.dashes(3, 2.0 * line, false),
            0x2506 => return self.dashes(3, line, true),
            0x2507 => return self.dashes(3, 2.0 * line, true),
            0x2508 => return self.dashes(4, line, false),
            0x2509 => return self.dashes(4, 2.0 * line, false),
            0x250a => return self.dashes(4, line, true),
            0x250b => return self.dashes(4, 2.0 * line, true),
            0x254c => return self.dashes(2, line, false),
            0x254d => return self.dashes(2, 2.0 * line, false),
            0x254e => return self.dashes(2, line, true),
            0x254f => return self.dashes(2, 2.0 * line, true),
            0x256d..=0x2570 => return vec![self.arc(code)],
            _ => {}
        }
        let diagonal = |from, to| {
            let mut path = BezPath::new();
            path.move_to(from);
            path.line_to(to);
            Part::Line(path, line)
        };
        let rising = || diagonal((0.0, height), (width, 0.0));
        let falling = || diagonal((0.0, 0.0), (width, height));
        match code {
            0x2571 => return vec![rising()],
            0x2572 => return vec![falling()],
            0x2573 => return vec![rising(), falling()],
            _ => {}
        }
        let start = (code - 0x2500) as usize * 5;
        let mut digits = LINES.as_bytes()[start..start + 4]
            .iter()
            .map(|digit| digit - b'0');
        let mut next = || digits.next().unwrap_or(0);
        self.joined([next(), next(), next(), next()])
    }

    fn joined(self, [up, right, down, left]: [u8; 4]) -> Vec<Part> {
        const HEAVY: u8 = 2;
        const DOUBLE: u8 = 3;
        let Self {
            width,
            height,
            line,
        } = self;
        // Where the lines are: the edges of a light one, of a heavy one, and of two.
        let edges = |length: f64| {
            let light = ((length - line) / 2.0).floor();
            let heavy = ((length - 2.0 * line) / 2.0).floor();
            (
                (light, light + line),
                (heavy, heavy + 2.0 * line),
                (light - line, light + 2.0 * line),
            )
        };
        let (light_x, heavy_x, double_x) = edges(width);
        let (light_y, heavy_y, double_y) = edges(height);

        // How far each goes past the middle, so that they join without gaps or anything that
        // sticks out. `first` and `second` are the two that cross it, and `other` is the one
        // across from it.
        let end = |this: u8,
                   other: u8,
                   first: u8,
                   second: u8,
                   light: (f64, f64),
                   heavy: (f64, f64),
                   double: (f64, f64)| {
            if first == HEAVY || second == HEAVY {
                heavy
            } else if first != second || this == other {
                if first == DOUBLE || second == DOUBLE {
                    double
                } else {
                    light
                }
            } else if first == 0 {
                light
            } else {
                // Two that go on there, which it ends at.
                (light.1, light.0)
            }
        };
        let up_end = end(up, down, left, right, light_y, heavy_y, double_y).1;
        let down_start = end(down, up, left, right, light_y, heavy_y, double_y).0;
        let left_end = end(left, right, up, down, light_x, heavy_x, double_x).1;
        let right_start = end(right, left, up, down, light_x, heavy_x, double_x).0;

        let mut parts = Vec::new();
        let mut add = |x0, y0, x1, y1| parts.push(Part::Fill(Rect::new(x0, y0, x1, y1), 1.0));
        // Of two lines, each goes as far as the one it turns into.
        let inner = |turn: u8, inner: f64, outer: f64| if turn == DOUBLE { inner } else { outer };
        match up {
            0 => {}
            DOUBLE => {
                add(double_x.0, 0.0, light_x.0, inner(left, light_y.0, up_end));
                add(light_x.1, 0.0, double_x.1, inner(right, light_y.0, up_end));
            }
            HEAVY => add(heavy_x.0, 0.0, heavy_x.1, up_end),
            _ => add(light_x.0, 0.0, light_x.1, up_end),
        }
        match down {
            0 => {}
            DOUBLE => {
                let (top_left, top_right) = (
                    inner(left, light_y.1, down_start),
                    inner(right, light_y.1, down_start),
                );
                add(double_x.0, top_left, light_x.0, height);
                add(light_x.1, top_right, double_x.1, height);
            }
            HEAVY => add(heavy_x.0, down_start, heavy_x.1, height),
            _ => add(light_x.0, down_start, light_x.1, height),
        }
        match left {
            0 => {}
            DOUBLE => {
                add(0.0, double_y.0, inner(up, light_x.0, left_end), light_y.0);
                add(0.0, light_y.1, inner(down, light_x.0, left_end), double_y.1);
            }
            HEAVY => add(0.0, heavy_y.0, left_end, heavy_y.1),
            _ => add(0.0, light_y.0, left_end, light_y.1),
        }
        match right {
            0 => {}
            DOUBLE => {
                let (top, bottom) = (
                    inner(up, light_x.1, right_start),
                    inner(down, light_x.1, right_start),
                );
                add(top, double_y.0, width, light_y.0);
                add(bottom, light_y.1, width, double_y.1);
            }
            HEAVY => add(right_start, heavy_y.0, width, heavy_y.1),
            _ => add(right_start, light_y.0, width, light_y.1),
        }
        parts
    }

    /// Spread so that they go on in the next cell.
    fn dashes(self, count: u32, thickness: f64, is_vertical: bool) -> Vec<Part> {
        let (length, across) = if is_vertical {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let gap = (length / f64::from(count) / 3.0).round().max(1.0);
        let start = ((across - thickness) / 2.0).floor();
        let end = start + thickness;
        (0..count)
            .map(|index| {
                let at = |index: u32| (length * f64::from(index) / f64::from(count)).round();
                let from = at(index) + (gap / 2.0).floor();
                let to = at(index + 1) - (gap / 2.0).ceil();
                let area = if is_vertical {
                    Rect::new(start, from, end, to)
                } else {
                    Rect::new(from, start, to, end)
                };
                Part::Fill(area, 1.0)
            })
            .collect()
    }

    fn arc(self, code: u32) -> Part {
        let middle = |length: f64| ((length - self.line) / 2.0).floor() + self.line / 2.0;
        let (x, y) = (middle(self.width), middle(self.height));
        let radius = (self.width.min(self.height) / 2.0).floor();
        let (to_right, to_bottom) = match code {
            0x256d => (true, true),
            0x256e => (false, true),
            0x256f => (false, false),
            _ => (true, false),
        };
        let (side_x, toward_x) = if to_right {
            (self.width, radius)
        } else {
            (0.0, -radius)
        };
        let (side_y, toward_y) = if to_bottom {
            (self.height, radius)
        } else {
            (0.0, -radius)
        };
        // How far the handles of a quarter of a circle are from its corner.
        let rest = 1.0 - 0.5523;
        let mut path = BezPath::new();
        path.move_to((x, side_y));
        path.line_to((x, y + toward_y));
        path.curve_to(
            (x, y + rest * toward_y),
            (x + rest * toward_x, y),
            (x + toward_x, y),
        );
        path.line_to((side_x, y));
        Part::Line(path, self.line)
    }

    fn block(self, code: u32) -> Vec<Part> {
        let Self { width, height, .. } = self;
        let (half_x, half_y) = ((width / 2.0).round(), (height / 2.0).round());
        let eighths = |length: f64, count: u32| (length * f64::from(count) / 8.0).round().max(1.0);
        let fill = |x0, y0, x1, y1| vec![Part::Fill(Rect::new(x0, y0, x1, y1), 1.0)];
        let shade = |opacity| vec![Part::Fill(Rect::new(0.0, 0.0, width, height), opacity)];
        // Above left, above right, below left and below right.
        let quadrants = |which: [bool; 4]| {
            let areas = [
                Rect::new(0.0, 0.0, half_x, half_y),
                Rect::new(half_x, 0.0, width, half_y),
                Rect::new(0.0, half_y, half_x, height),
                Rect::new(half_x, half_y, width, height),
            ];
            let filled = areas.into_iter().zip(which).filter(|(_, is_in)| *is_in);
            filled.map(|(area, _)| Part::Fill(area, 1.0)).collect()
        };
        match code {
            0x2580 => fill(0.0, 0.0, width, half_y),
            0x2584 => fill(0.0, half_y, width, height),
            0x2581..=0x2588 => fill(0.0, height - eighths(height, code - 0x2580), width, height),
            0x258c => fill(0.0, 0.0, half_x, height),
            0x2589..=0x258f => fill(0.0, 0.0, eighths(width, 0x2590 - code), height),
            0x2590 => fill(half_x, 0.0, width, height),
            0x2591 => shade(0.25),
            0x2592 => shade(0.5),
            0x2593 => shade(0.75),
            0x2594 => fill(0.0, 0.0, width, eighths(height, 1)),
            0x2595 => fill(width - eighths(width, 1), 0.0, width, height),
            0x2596 => quadrants([false, false, true, false]),
            0x2597 => quadrants([false, false, false, true]),
            0x2598 => quadrants([true, false, false, false]),
            0x2599 => quadrants([true, false, true, true]),
            0x259a => quadrants([true, false, false, true]),
            0x259b => quadrants([true, true, true, false]),
            0x259c => quadrants([true, true, false, true]),
            0x259d => quadrants([false, true, false, false]),
            0x259e => quadrants([false, true, true, false]),
            _ => quadrants([false, true, true, true]),
        }
    }

    fn braille(self, dots: u32) -> Vec<Part> {
        // The first six go down both columns, and the last two are below them.
        const PLACES: [(u32, u32); 8] = [
            (0, 0),
            (0, 1),
            (0, 2),
            (1, 0),
            (1, 1),
            (1, 2),
            (0, 3),
            (1, 3),
        ];
        let size = (self.width / 4.0).min(self.height / 8.0).round().max(1.0);
        let at = |index: u32, count: u32, length: f64| {
            let space = length / f64::from(count);
            (space * f64::from(index) + (space - size) / 2.0).round()
        };
        let set = PLACES.iter().enumerate();
        set.filter(|(bit, _)| dots & (1 << bit) != 0)
            .map(|(_, (column, row))| {
                let corner = Point::new(at(*column, 2, self.width), at(*row, 4, self.height));
                Part::Fill(Rect::from_origin_size(corner, (size, size)), 1.0)
            })
            .collect()
    }

    fn arrow(self, code: u32) -> Vec<Part> {
        let Self {
            width,
            height,
            line,
        } = self;
        let (base, tip) = if code < 0xe0b2 {
            (0.0, width)
        } else {
            (width, 0.0)
        };
        let mut path = BezPath::new();
        path.move_to((base, 0.0));
        path.line_to((tip, height / 2.0));
        path.line_to((base, height));
        if code.is_multiple_of(2) {
            path.close_path();
            vec![Part::Path(path)]
        } else {
            vec![Part::Line(path, line)]
        }
    }

    /// Two columns with three blocks each. Those that are also in other characters are left out.
    fn sextant(self, index: u32) -> Vec<Part> {
        let blocks = index + 1 + u32::from(index >= 20) + u32::from(index >= 40);
        let x = [0.0, (self.width / 2.0).round(), self.width];
        let y = [0, 1, 2, 3].map(|row| (self.height * f64::from(row) / 3.0).round());
        (0..6)
            .filter(|bit| blocks & (1 << bit) != 0)
            .map(|bit| {
                let (column, row) = (bit as usize % 2, bit as usize / 2);
                Part::Fill(Rect::new(x[column], y[row], x[column + 1], y[row + 1]), 1.0)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: Cell = Cell {
        width: 9.0,
        height: 19.0,
        line: 1.0,
    };

    /// Which pixels a character fills.
    fn pixels(letter: char) -> Vec<Vec<bool>> {
        let mut rows = vec![vec![false; 9]; 19];
        for part in parts(letter, CELL).unwrap() {
            let Part::Fill(area, _) = part else {
                continue;
            };
            assert_eq!(area, area.round(), "{letter} isn't in whole pixels");
            for row in &mut rows[area.y0 as usize..area.y1 as usize] {
                row[area.x0 as usize..area.x1 as usize].fill(true);
            }
        }
        rows
    }

    #[test]
    fn lines_join() {
        // What each side looks like has to be the same as in the lines it goes on with.
        let (light, heavy, double) = (pixels('│'), pixels('┃'), pixels('║'));
        let (flat, thick, twice) = (pixels('─'), pixels('━'), pixels('═'));
        for (index, letter) in ('\u{2500}'..='\u{257f}').enumerate() {
            let sides = &LINES.as_bytes()[index * 5..index * 5 + 4];
            if sides == b"0000" {
                continue;
            }
            let all = pixels(letter);
            let empty = vec![false; 9];
            let row = |side: u8| match side {
                b'0' => &empty,
                b'1' => &light[0],
                b'2' => &heavy[0],
                _ => &double[0],
            };
            assert_eq!(all[0], *row(sides[0]), "{letter} above");
            assert_eq!(all[18], *row(sides[2]), "{letter} below");
            let column = |picture: &[Vec<bool>], x: usize| -> Vec<bool> {
                picture.iter().map(|row| row[x]).collect()
            };
            let of = |side: u8| match side {
                b'0' => vec![false; 19],
                b'1' => column(&flat, 0),
                b'2' => column(&thick, 0),
                _ => column(&twice, 0),
            };
            assert_eq!(column(&all, 8), of(sides[1]), "{letter} on the right");
            assert_eq!(column(&all, 0), of(sides[3]), "{letter} on the left");
        }
    }

    #[test]
    fn corners_are_closed() {
        let picture = |letter: char| -> Vec<String> {
            let rows = pixels(letter).into_iter().skip(7).take(5);
            rows.map(|row| row.iter().map(|is| if *is { '#' } else { '.' }).collect())
                .collect()
        };
        assert_eq!(
            picture('╔'),
            [
                ".........",
                "...######",
                "...#.....",
                "...#.####",
                "...#.#..."
            ]
        );
        assert_eq!(
            picture('╬'),
            [
                "...#.#...",
                "####.####",
                ".........",
                "####.####",
                "...#.#..."
            ]
        );
        assert_eq!(
            picture('┌'),
            [
                ".........",
                ".........",
                "....#####",
                "....#....",
                "....#...."
            ]
        );
    }

    #[test]
    fn halves_fill_the_cell() {
        let (upper, lower) = (pixels('▀'), pixels('▄'));
        for (upper, lower) in upper.iter().flatten().zip(lower.iter().flatten()) {
            assert!(upper ^ lower);
        }
        assert!(pixels('█').iter().flatten().all(|is_filled| *is_filled));
        // The last one is all but the first of its blocks.
        let last = pixels('\u{1fb3b}');
        assert!(!last[0][0] && last[0][8] && last[18][0] && last[18][8]);
    }

    #[test]
    fn the_font_has_the_rest() {
        assert_eq!(parts('a', CELL), None);
        assert_eq!(parts('\u{1fb3c}', CELL), None);
    }
}
