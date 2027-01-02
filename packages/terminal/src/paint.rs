//! Draws the screen. Everything is in physical pixels here, and cells are whole ones, so that
//! colors join and letters look the same wherever they are.

use std::collections::HashMap;

use thinpane_native::{
    Context,
    anyrender::{AntiAliasing, Glyph, GlyphPixelSnap, PaintScene, Scene},
    kurbo::{Affine, BezPath, Point, Rect, Shape, Size, Stroke, Vec2},
    peniko::{Color, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality},
    text::{Glyphs, Metrics, Style},
};

use crate::{
    ghostty::{Cell, Cells, Cursor, CursorShape, Link, Rgb, Row, Screen, ScreenColors, Underline},
    symbols::{self, Part},
    terminal::MAX_CELLS,
};

/// How many different letters are kept between frames. Programs can show any number of them.
const MAX_LETTERS: usize = 8192;
/// The same for fonts, which count again in each size.
const MAX_FONTS: usize = 1024;
/// From how many on bands are drawn as an image.
const MANY_BANDS: usize = 500;
/// Makes an emoji of the letter before it.
const EMOJI_SELECTOR: char = '\u{fe0f}';
/// How much dim text is seen.
const FAINT: f32 = 0.5;

/// What the app chose.
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    pub family: String,
    /// In logical pixels.
    pub size: f64,
    /// As a multiple of the font's own.
    pub line_height: f64,
}

/// The colors that only matter here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub selection: Color,
    /// The letter that a block covers. It has the background's color without one.
    pub cursor_text: Option<Color>,
}

/// What's drawn besides the screen.
pub struct Extras<'a> {
    pub look: Look,
    /// How far the first row is scrolled out.
    pub row_offset: f64,
    /// How many rows are above the first one.
    pub first_row: u64,
    pub is_focused: bool,
    pub shows_cursor: bool,
    /// What an input method hasn't finished.
    pub composed: &'a str,
    pub link: Option<&'a Link>,
}

/// What cells have in common.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Grid {
    pub cell: symbols::Cell,
    /// How far down a letter's baseline is in its cell.
    baseline: f64,
    metrics: Metrics,
}

impl Default for symbols::Cell {
    fn default() -> Self {
        Self {
            width: 1.0,
            height: 1.0,
            line: 1.0,
        }
    }
}

/// A font and its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Ink {
    /// Its index in the painter's fonts.
    font: usize,
    color: [u8; 4],
}

/// A letter with its accents, or an emoji.
type Letter = Box<[(usize, Glyph)]>;

/// Cells next to each other that are filled with a color, all of their height or a part of it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    columns: (u16, u16),
    /// Its top and its bottom, in physical pixels.
    rows: (u32, u32),
    color: [u8; 3],
}

/// A row that's ready to draw. It's the same until something in it changes.
#[derive(Default)]
struct Painted {
    selection: Option<(u16, u16)>,
    bands: Vec<Band>,
    letters: Vec<(Ink, Vec<Glyph>)>,
    parts: Vec<(Part, Color)>,
    text: String,
    cells: Vec<Cell>,
}

#[derive(Default)]
pub struct Painter {
    font: Option<(Font, f64)>,
    colors: Option<ScreenColors>,
    pub grid: Grid,
    fonts: Vec<Glyphs>,
    /// By whether they're bold and italic, and how many columns they have.
    letters: [HashMap<Box<str>, Letter>; 8],
    rows: HashMap<[u64; 2], Painted>,
}

fn to_color(color: Rgb) -> Color {
    Color::from_rgb8(color.r, color.g, color.b)
}

fn same_colors(a: &ScreenColors, b: &ScreenColors) -> bool {
    a.background == b.background && a.foreground == b.foreground && a.palette == b.palette
}

impl Painter {
    /// Measures the font if it's another one.
    pub fn use_font(&mut self, font: &Font, context: &Context) {
        let wanted = (font.clone(), context.scale);
        if self.font.as_ref() == Some(&wanted) {
            return;
        }
        let style = style(font, context.scale, false, false);
        let line = context.line("M", &style);
        let advance: f64 = line.clusters.iter().map(|cluster| cluster.advance).sum();
        let metrics = line.metrics;
        let own = metrics.ascender + metrics.descender.abs();
        let height = (own * font.line_height).round().max(1.0);
        self.grid = Grid {
            cell: symbols::Cell {
                width: advance.round().max(1.0),
                height,
                line: metrics.underline.thickness.round().max(1.0),
            },
            baseline: ((height - own) / 2.0 + metrics.ascender).round(),
            metrics,
        };
        self.fonts.clear();
        self.letters = Default::default();
        self.rows.clear();
        self.font = Some(wanted);
    }

    /// How many columns and rows fit.
    pub fn fit(&self, size: Size, scale: f64) -> (u16, u16) {
        let count =
            |length: f64, cell: f64| ((length * scale + 0.01) / cell).clamp(1.0, MAX_CELLS.into());
        (
            count(size.width, self.grid.cell.width) as u16,
            count(size.height, self.grid.cell.height) as u16,
        )
    }

    pub fn draw(&mut self, screen: &mut Screen, context: &Context, extras: &Extras) -> Scene {
        let colors = screen.colors();
        let is_same = self
            .colors
            .as_ref()
            .is_some_and(|old| same_colors(old, &colors));
        let is_full = self.letters.iter().any(|kept| kept.len() > MAX_LETTERS);
        if is_full || self.fonts.len() > MAX_FONTS {
            self.fonts.clear();
            self.letters = Default::default();
            self.rows.clear();
        }
        if !is_same || screen.is_all_dirty() {
            self.rows.clear();
        }
        self.colors = Some(colors);

        let mut scene = Scene::new();
        let to_view = Affine::scale(1.0 / context.scale);
        let background = to_color(colors.background);
        let whole = context.size.to_rect();
        fill(&mut scene, Affine::IDENTITY, background, &whole);
        let (columns, count) = screen.size();
        let cell = self.grid.cell;
        let area = Rect::new(
            0.0,
            0.0,
            f64::from(columns) * cell.width,
            f64::from(count) * cell.height,
        );
        let is_scrolled = extras.row_offset > 0.0;
        if is_scrolled {
            scene.push_clip_layer(Fill::NonZero, to_view, &area);
        }

        let mut shown = Vec::new();
        screen.for_each_row(|row, cells| {
            // The one below is only seen then.
            if row.index >= i32::from(count) && !is_scrolled {
                return;
            }
            let is_kept = !row.is_dirty
                && self
                    .rows
                    .get(&row.id)
                    .is_some_and(|painted| painted.selection == row.selection);
            if !is_kept {
                let painted = self.paint(row, cells, &colors, context);
                self.rows.insert(row.id, painted);
            }
            shown.push((row.index, row.id));
        });
        let top = |index: i32| f64::from(index) * cell.height - extras.row_offset;

        // Programs can show pictures with them.
        let bands = shown.iter().map(|(_, id)| self.rows[id].bands.len());
        let has_image = bands.sum::<usize>() > MANY_BANDS;
        if has_image {
            self.draw_bands(
                &mut scene,
                to_view,
                &shown,
                columns,
                top(0),
                colors.background,
            );
        }

        // All letters that look the same are drawn at once, as there can be a lot of them.
        let mut letters: Vec<(Ink, Vec<Glyph>)> = Vec::new();
        let mut places: HashMap<Ink, usize> = HashMap::new();
        for (index, id) in &shown {
            let row = &self.rows[id];
            let y = top(*index);
            if !has_image {
                for band in &row.bands {
                    fill(&mut scene, to_view, band.color(), &band.area(y, cell));
                }
            }
            if let Some((first, last)) = row.selection {
                let (left, right) = (
                    f64::from(first) * cell.width,
                    f64::from(last + 1) * cell.width,
                );
                let area = Rect::new(left, y, right, y + cell.height);
                fill(&mut scene, to_view, extras.look.selection, &area);
            }
            for (ink, glyphs) in &row.letters {
                let place = *places.entry(*ink).or_insert_with(|| {
                    letters.push((*ink, Vec::new()));
                    letters.len() - 1
                });
                letters[place].1.extend(glyphs.iter().map(|glyph| Glyph {
                    y: glyph.y + y as f32,
                    ..*glyph
                }));
            }
        }
        for (ink, glyphs) in letters {
            self.draw_letters(&mut scene, to_view, ink, glyphs);
        }
        for (index, id) in &shown {
            let transform = to_view * Affine::translate((0.0, top(*index)));
            for (part, color) in &self.rows[id].parts {
                draw_part(&mut scene, transform, part, *color);
            }
        }
        if let Some(link) = extras.link {
            self.draw_link(&mut scene, to_view, link, extras, (columns, count));
        }
        let cursor = screen.cursor();
        if let Some(cursor) = cursor {
            let row = shown
                .iter()
                .find(|(index, _)| *index == i32::from(cursor.row));
            let row = row.map(|(_, id)| *id);
            let corner = Point::new(
                f64::from(cursor.column) * cell.width,
                top(cursor.row.into()),
            );
            if !extras.composed.is_empty() {
                self.draw_composed(&mut scene, to_view, corner, area.width(), extras, context);
            } else if extras.shows_cursor || !extras.is_focused {
                self.draw_cursor(&mut scene, to_view, corner, cursor, row, extras);
            }
        }
        if is_scrolled {
            scene.pop_layer();
        }
        self.rows
            .retain(|id, _| shown.iter().any(|(_, shown)| shown == id));
        scene
    }

    fn paint(
        &mut self,
        row: &Row,
        cells: &mut Cells,
        colors: &ScreenColors,
        context: &Context,
    ) -> Painted {
        let Grid { cell, metrics, .. } = self.grid;
        let mut painted = Painted {
            selection: row.selection,
            ..Painted::default()
        };
        let mut text = String::new();
        let cells = cells.read(&mut text, &colors.palette);
        for each in &cells {
            let left = f64::from(each.column) * cell.width;
            let right = left + f64::from(each.columns()) * cell.width;
            let (own_text, own_background) = own_colors(each, colors);
            let is_selected = row
                .selection
                .is_some_and(|(first, last)| (first..=last).contains(&each.column));
            let color = if is_selected && each.is_inverse {
                to_color(own_background.unwrap_or(colors.background))
            } else {
                to_color(own_text)
            };
            let color = if each.is_faint {
                color.multiply_alpha(FAINT)
            } else {
                color
            };
            if let Some(background) = own_background.filter(|_| !is_selected) {
                let height = cell.height as u32;
                painted.add_band(each, (0, height), background);
            }

            if each.is_invisible {
                continue;
            }
            let letters = &text[each.start..each.end];
            let parts = letters.chars().next().and_then(|letter| {
                let cell = symbols::Cell {
                    width: right - left,
                    ..cell
                };
                symbols::parts(letter, cell)
            });
            if let Some(parts) = parts {
                for part in parts {
                    match part {
                        // What's selected is drawn over bands.
                        Part::Fill(area, 1.0)
                            if row.selection.is_none()
                                && !each.is_faint
                                && (area.x0, area.x1) == (0.0, right - left) =>
                        {
                            painted.add_band(each, (area.y0 as u32, area.y1 as u32), own_text);
                        }
                        part => painted.add_part(moved(part, left), color),
                    }
                }
            } else if !letters.trim_ascii().is_empty() {
                let baseline = self.grid.baseline;
                for (font, glyph) in self.letter(letters, each, context) {
                    let glyph = Glyph {
                        x: glyph.x + left as f32,
                        y: glyph.y + baseline as f32,
                        ..*glyph
                    };
                    let ink = Ink {
                        font: *font,
                        color: color.to_rgba8().to_u8_array(),
                    };
                    painted.add_letter(ink, glyph);
                }
            }

            let baseline = self.grid.baseline;
            let under = baseline - metrics.underline.top;
            let line_color = each.underline_color.map_or(color, to_color);
            // It stays in the cell, whatever the font says.
            let under = under
                .round()
                .min(cell.height - cell.line)
                .max(baseline + 1.0);
            for part in underline(each.underline, left, right, under, cell) {
                painted.add_part(part, line_color);
            }
            let mut line = |y: f64| {
                let area = Rect::new(left, y, right, y + cell.line);
                painted.add_part(Part::Fill(area, 1.0), color);
            };
            if each.is_struck {
                line((baseline - metrics.strikethrough.top).round());
            }
            if each.has_overline {
                line(0.0);
            }
        }
        painted.text = text;
        painted.cells = cells;
        painted
    }

    /// The glyphs of a letter, from where its cell starts on the baseline.
    fn letter(&mut self, text: &str, cell: &Cell, context: &Context) -> &[(usize, Glyph)] {
        let index = usize::from(cell.is_bold)
            | usize::from(cell.is_italic) << 1
            | usize::from(cell.is_wide) << 2;
        if !self.letters[index].contains_key(text) {
            let letter = self.shape(text, cell, context);
            self.letters[index].insert(text.into(), letter);
        }
        &self.letters[index][text]
    }

    fn shape(&mut self, text: &str, cell: &Cell, context: &Context) -> Letter {
        let Some((font, scale)) = &self.font else {
            return Letter::default();
        };
        let mut style = style(font, *scale, cell.is_bold, cell.is_italic);
        // The app's font can have a letter like ❤ too, and would be used for the emoji.
        if text.contains(EMOJI_SELECTOR) {
            style.font_family = Some("emoji");
        }
        let runs = context.glyphs(text, &style);
        let columns = f64::from(cell.columns());
        let space = columns * self.grid.cell.width;
        let advance: f64 = runs.iter().map(|run| run.advance).sum();
        // Other fonts can have wider letters. The app's own can only be as much wider as it was
        // rounded.
        let fit = if advance > space + columns {
            space / advance
        } else {
            1.0
        };
        let start = ((space - advance * fit) / 2.0).round();
        let mut letter = Vec::new();
        for mut run in runs {
            let glyphs = std::mem::take(&mut run.glyphs);
            run.size *= fit as f32;
            let same = self.fonts.iter().position(|font| {
                font.font.data.id() == run.font.data.id()
                    && font.font.index == run.font.index
                    && font.size == run.size
                    && font.coords == run.coords
                    && font.embolden == run.embolden
                    && font.skew == run.skew
            });
            let index = same.unwrap_or_else(|| {
                self.fonts.push(run);
                self.fonts.len() - 1
            });
            letter.extend(glyphs.into_iter().map(|glyph| {
                let glyph = Glyph {
                    x: (f64::from(glyph.x) * fit + start) as f32,
                    y: (f64::from(glyph.y) * fit) as f32,
                    ..glyph
                };
                (index, glyph)
            }));
        }
        letter.into()
    }

    /// Draws all bands as an image that's as wide as there are columns. One by one, thousands of them
    /// take longer than there's time for.
    fn draw_bands(
        &self,
        scene: &mut Scene,
        transform: Affine,
        shown: &[(i32, [u64; 2])],
        columns: u16,
        top: f64,
        background: Rgb,
    ) {
        let cell = self.grid.cell;
        let (width, row_height) = (usize::from(columns), cell.height as usize);
        let count = shown.iter().map(|(index, _)| index + 1).max().unwrap_or(0);
        let height = count.max(0) as usize * row_height;
        let Rgb { r, g, b } = background;
        let mut pixels = [r, g, b, 255].repeat(width * height);
        for (index, id) in shown {
            let Ok(index) = usize::try_from(*index) else {
                continue;
            };
            for band in &self.rows[id].bands {
                let [red, green, blue] = band.color;
                let (start, end) = (usize::from(band.columns.0), usize::from(band.columns.1));
                for y in band.rows.0 as usize..(band.rows.1 as usize).min(row_height) {
                    let line = (index * row_height + y) * width;
                    let line = &mut pixels[line * 4..(line + width) * 4];
                    for pixel in line[start * 4..end.min(width) * 4].as_chunks_mut().0 {
                        *pixel = [red, green, blue, 255];
                    }
                }
            }
        }
        let image = ImageData {
            data: pixels.into(),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: width as u32,
            height: height as u32,
        };
        let brush = ImageBrush::new(image).with_quality(ImageQuality::Low);
        let area = Rect::new(0.0, 0.0, width as f64 * cell.width, height as f64);
        scene.fill(
            Fill::NonZero,
            transform * Affine::translate((0.0, top)),
            brush.as_ref(),
            Some(Affine::scale_non_uniform(cell.width, 1.0)),
            &area,
            AntiAliasing::Enabled,
        );
    }

    fn draw_letters(&self, scene: &mut Scene, transform: Affine, ink: Ink, glyphs: Vec<Glyph>) {
        let font = &self.fonts[ink.font];
        let [red, green, blue, alpha] = ink.color;
        scene.draw_glyphs(
            &font.font,
            font.size,
            GlyphPixelSnap::Baseline,
            &font.coords,
            font.embolden,
            Fill::NonZero,
            Color::from_rgba8(red, green, blue, 255),
            // For emoji too.
            f32::from(alpha) / 255.0,
            transform,
            font.skew,
            glyphs.into_iter(),
            AntiAliasing::Enabled,
        );
    }

    fn draw_cursor(
        &self,
        scene: &mut Scene,
        transform: Affine,
        corner: Point,
        cursor: Cursor,
        row: Option<[u64; 2]>,
        extras: &Extras,
    ) {
        let colors = self.colors.as_ref().expect("there's a screen");
        let cell = self.grid.cell;
        let row = row.map(|id| &self.rows[&id]);
        let under = row.and_then(|row| {
            let cell = row.cells.iter().find(|cell| cell.column == cursor.column)?;
            Some((row, cell))
        });
        let is_wide = under.is_some_and(|(_, cell)| cell.is_wide);
        let width = cell.width * if is_wide { 2.0 } else { 1.0 };
        let color = to_color(if colors.cursor_has_value {
            colors.cursor
        } else {
            colors.foreground
        });
        let thickness = (cell.width / 8.0).round().max(cell.line);
        let whole = Rect::from_origin_size(corner, (width, cell.height));
        let shape = if extras.is_focused {
            cursor.shape
        } else {
            CursorShape::Hollow
        };
        match shape {
            CursorShape::Bar => {
                let bar = Rect {
                    x1: corner.x + thickness,
                    ..whole
                };
                fill(scene, transform, color, &bar);
            }
            CursorShape::Underline => {
                let bar = Rect {
                    y0: whole.y1 - thickness,
                    ..whole
                };
                fill(scene, transform, color, &bar);
            }
            CursorShape::Hollow => {
                let line = cell.line;
                let (top, bottom) = (
                    Rect {
                        y1: whole.y0 + line,
                        ..whole
                    },
                    Rect {
                        y0: whole.y1 - line,
                        ..whole
                    },
                );
                let middle = Rect {
                    y0: top.y1,
                    y1: bottom.y0,
                    ..whole
                };
                let left = Rect {
                    x1: whole.x0 + line,
                    ..middle
                };
                let right = Rect {
                    x0: whole.x1 - line,
                    ..middle
                };
                for side in [top, bottom, left, right] {
                    fill(scene, transform, color, &side);
                }
            }
            CursorShape::Block => {
                fill(scene, transform, color, &whole);
                let Some((row, under)) = under.filter(|(_, cell)| !cell.is_invisible) else {
                    return;
                };
                let text = extras
                    .look
                    .cursor_text
                    .unwrap_or(to_color(colors.background));
                self.draw_covered(scene, transform, whole, row, under, text);
            }
        }
    }

    /// Draws what the cursor is on again, in another color.
    fn draw_covered(
        &self,
        scene: &mut Scene,
        transform: Affine,
        area: Rect,
        row: &Painted,
        cell: &Cell,
        color: Color,
    ) {
        let letters = &row.text[cell.start..cell.end];
        let to_cell = transform * Affine::translate((area.x0, area.y0));
        let here = symbols::Cell {
            width: area.width(),
            ..self.grid.cell
        };
        let parts = letters
            .chars()
            .next()
            .and_then(|letter| symbols::parts(letter, here));
        if let Some(parts) = parts {
            for part in parts {
                draw_part(scene, to_cell, &part, color);
            }
            return;
        }
        let index = usize::from(cell.is_bold)
            | usize::from(cell.is_italic) << 1
            | usize::from(cell.is_wide) << 2;
        let Some(letter) = self.letters[index].get(letters) else {
            return;
        };
        scene.push_clip_layer(Fill::NonZero, transform, &area);
        for (font, glyph) in letter {
            let glyph = Glyph {
                y: glyph.y + self.grid.baseline as f32,
                ..*glyph
            };
            let ink = Ink {
                font: *font,
                color: color.to_rgba8().to_u8_array(),
            };
            self.draw_letters(scene, to_cell, ink, vec![glyph]);
        }
        scene.pop_layer();
    }

    /// Draws what an input method hasn't finished where the cursor is, as far as it fits.
    fn draw_composed(
        &self,
        scene: &mut Scene,
        transform: Affine,
        corner: Point,
        width: f64,
        extras: &Extras,
        context: &Context,
    ) {
        let (Some((font, scale)), Some(colors)) = (&self.font, &self.colors) else {
            return;
        };
        let Grid { cell, baseline, .. } = self.grid;
        let runs = context.glyphs(extras.composed, &style(font, *scale, false, false));
        let advance: f64 = runs.iter().map(|run| run.advance).sum();
        let advance = advance.ceil();
        let left = corner.x.min((width - advance).max(0.0));
        let area = Rect::new(left, corner.y, left + advance, corner.y + cell.height);
        fill(scene, transform, to_color(colors.background), &area);
        let color = to_color(colors.foreground);
        for run in runs {
            scene.draw_glyphs(
                &run.font,
                run.size,
                GlyphPixelSnap::Baseline,
                &run.coords,
                run.embolden,
                Fill::NonZero,
                color,
                1.0,
                transform * Affine::translate((left, corner.y + baseline)),
                run.skew,
                run.glyphs.into_iter(),
                AntiAliasing::Enabled,
            );
        }
        let line = Rect {
            y0: area.y1 - cell.line,
            ..area
        };
        fill(scene, transform, color, &line);
        let cursor = Rect {
            x0: area.x1,
            x1: area.x1 + cell.line,
            ..area
        };
        fill(scene, transform, color, &cursor);
    }

    fn draw_link(
        &self,
        scene: &mut Scene,
        transform: Affine,
        link: &Link,
        extras: &Extras,
        (columns, rows): (u16, u16),
    ) {
        let Grid { cell, .. } = self.grid;
        let colors = self.colors.as_ref().expect("there's a screen");
        for row in link.start.0..=link.end.0 {
            let Some(index) = u64::from(row).checked_sub(extras.first_row) else {
                continue;
            };
            if index > u64::from(rows) {
                break;
            }
            let first = if row == link.start.0 { link.start.1 } else { 0 };
            let last = if row == link.end.0 {
                link.end.1 + 1
            } else {
                columns
            };
            let bottom = (index as f64 + 1.0) * cell.height - extras.row_offset;
            let line = Rect::new(
                f64::from(first) * cell.width,
                bottom - cell.line,
                f64::from(last) * cell.width,
                bottom,
            );
            fill(scene, transform, to_color(colors.foreground), &line);
        }
    }
}

impl Band {
    fn color(&self) -> Color {
        let [red, green, blue] = self.color;
        Color::from_rgb8(red, green, blue)
    }

    /// In a row that starts at `top`.
    fn area(&self, top: f64, cell: symbols::Cell) -> Rect {
        Rect::new(
            f64::from(self.columns.0) * cell.width,
            top + f64::from(self.rows.0),
            f64::from(self.columns.1) * cell.width,
            top + f64::from(self.rows.1),
        )
    }
}

impl Painted {
    fn add_band(&mut self, cell: &Cell, rows: (u32, u32), color: Rgb) {
        let (start, end) = (cell.column, cell.column + cell.columns());
        let color = [color.r, color.g, color.b];
        if let Some(last) = self.bands.last_mut()
            && (last.columns.1, last.rows, last.color) == (start, rows, color)
        {
            last.columns.1 = end;
        } else {
            self.bands.push(Band {
                columns: (start, end),
                rows,
                color,
            });
        }
    }

    fn add_letter(&mut self, ink: Ink, glyph: Glyph) {
        // Mostly it's like the one before.
        let same = self
            .letters
            .iter_mut()
            .rev()
            .find(|(other, _)| *other == ink);
        if let Some((_, glyphs)) = same {
            glyphs.push(glyph);
        } else {
            self.letters.push((ink, vec![glyph]));
        }
    }

    fn add_part(&mut self, part: Part, color: Color) {
        if let Part::Fill(area, opacity) = &part
            && let Some((Part::Fill(last, other), last_color)) = self.parts.last_mut()
            && (last.x1, last.y0, last.y1) == (area.x0, area.y0, area.y1)
            && (*other, *last_color) == (*opacity, color)
        {
            last.x1 = area.x1;
        } else {
            self.parts.push((part, color));
        }
    }
}

fn style(font: &Font, scale: f64, is_bold: bool, is_italic: bool) -> Style<'_> {
    Style {
        font_family: Some(&font.family),
        font_size: (font.size * scale) as f32,
        font_weight: if is_bold { 700.0 } else { 400.0 },
        italic: is_italic,
        ..Style::default()
    }
}

/// What a cell's text and its background look like. Without the second, that's the screen's.
fn own_colors(cell: &Cell, colors: &ScreenColors) -> (Rgb, Option<Rgb>) {
    let text = cell.text_color.unwrap_or(colors.foreground);
    if cell.is_inverse {
        (cell.background.unwrap_or(colors.background), Some(text))
    } else {
        (text, cell.background)
    }
}

fn moved(part: Part, x: f64) -> Part {
    let by = Affine::translate((x, 0.0));
    match part {
        Part::Fill(area, opacity) => Part::Fill(area + Vec2::new(x, 0.0), opacity),
        Part::Path(path) => Part::Path(by * path),
        Part::Line(path, thickness) => Part::Line(by * path, thickness),
    }
}

fn underline(kind: Underline, left: f64, right: f64, y: f64, cell: symbols::Cell) -> Vec<Part> {
    let line = cell.line;
    let bar = |x0: f64, x1: f64, y: f64| Part::Fill(Rect::new(x0, y, x1, y + line), 1.0);
    match kind {
        Underline::None => Vec::new(),
        Underline::Single => vec![bar(left, right, y)],
        Underline::Double => {
            let second = (y + 2.0 * line).min(cell.height - line);
            vec![
                bar(left, right, second - 2.0 * line),
                bar(left, right, second),
            ]
        }
        // Each goes on in the next cell, so they're as long as it is.
        Underline::Dotted | Underline::Dashed => {
            let count = if kind == Underline::Dotted {
                (cell.width / (2.0 * line)).floor().max(1.0)
            } else {
                2.0
            };
            let step = cell.width / count;
            let total = ((right - left) / step).round() as u32;
            (0..total)
                .map(|index| {
                    let start = (left + f64::from(index) * step).round();
                    let end = (start + step / 2.0).round().max(start + line);
                    bar(start, end, y)
                })
                .collect()
        }
        Underline::Curly => {
            let height = (cell.height - y - line).clamp(line, 3.0 * line);
            let (top, bottom) = (y + line / 2.0, y + line / 2.0 + height);
            let middle = f64::midpoint(top, bottom);
            let mut path = BezPath::new();
            path.move_to((left, middle));
            let mut x = left;
            while x < right - 0.5 {
                let half = cell.width / 2.0;
                // That's how high a curve with these handles is.
                let reach = (bottom - middle) * 4.0 / 3.0;
                path.curve_to(
                    (x + half / 2.0, middle - reach),
                    (x + half / 2.0, middle - reach),
                    (x + half, middle),
                );
                path.curve_to(
                    (x + half * 1.5, middle + reach),
                    (x + half * 1.5, middle + reach),
                    (x + cell.width, middle),
                );
                x += cell.width;
            }
            vec![Part::Line(path, line)]
        }
    }
}

fn draw_part(scene: &mut Scene, transform: Affine, part: &Part, color: Color) {
    match part {
        Part::Fill(area, opacity) => {
            fill(scene, transform, color.multiply_alpha(*opacity), area);
        }
        Part::Path(path) => scene.fill(
            Fill::NonZero,
            transform,
            color,
            None,
            path,
            AntiAliasing::Enabled,
        ),
        Part::Line(path, thickness) => scene.stroke(
            &Stroke::new(*thickness).with_caps(thinpane_native::kurbo::Cap::Butt),
            transform,
            color,
            None,
            path,
            AntiAliasing::Enabled,
        ),
    }
}

fn fill(scene: &mut Scene, transform: Affine, color: Color, area: &impl Shape) {
    scene.fill(
        Fill::NonZero,
        transform,
        color,
        None,
        area,
        AntiAliasing::Enabled,
    );
}
