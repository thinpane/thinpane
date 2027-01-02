//! Text layout and drawing. The same layout measures text and draws it.

mod change;
mod cut;
mod decoration;
mod direction;
mod draw;
mod editor;
mod fonts;
mod history;
mod line;
mod spans;
mod transform;

use std::{borrow::Cow, fmt, num::NonZeroUsize};

use kurbo::{Size, Vec2};
use parley::{
    AlignmentOptions, FontFamily, FontFamilyName, FontStyle, FontWeight, InlineBox, Language,
    Layout, LayoutContext, LineHeight, OverflowWrap, StyleProperty, VerticalAlign,
};
use peniko::Color;

pub use change::follow_change;
pub use decoration::{Decoration, LineStyle};
pub use draw::{Highlight, LineInfo, to_whole_pixels};
pub use editor::{Deletion, Editor, Motion, Spot, Unit};
pub use fonts::FontFile;
pub use line::{Bar, Cluster, Glyphs, Line, Metrics, Picture};
pub use parley::{Alignment, BaseDirection, LineBreak};
pub use spans::{Character, Span, SpanPosition};
pub use transform::Transform;

use fonts::Fonts;

/// Text with a single style, or a view in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Run<'a> {
    pub text: &'a str,
    pub style: Style<'a>,
    /// For a view in the text, its size.
    pub view: Option<Size>,
}

impl<'a> Run<'a> {
    pub fn text(text: &'a str, style: Style<'a>) -> Self {
        Self {
            text,
            style,
            view: None,
        }
    }

    /// A view that sits on the text's baseline.
    pub fn view(size: Size, style: Style<'a>) -> Self {
        Self {
            // What Unicode has for objects in text.
            text: "\u{fffc}",
            style,
            view: Some(size),
        }
    }

    /// The same with larger or smaller letters. Views keep their size.
    fn scaled(&self, scale: f32) -> Self {
        let style = &self.style;
        Self {
            style: Style {
                font_size: style.font_size * scale,
                letter_spacing: style.letter_spacing * scale,
                line_height: style.line_height.map(|height| height * scale),
                ..style.clone()
            },
            ..*self
        }
    }
}

/// Lengths are in logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Style<'a> {
    /// A font's name or one of CSS's generic families. The system's sans-serif
    /// fonts are used without one, and for characters it doesn't have.
    pub font_family: Option<&'a str>,
    pub font_size: f32,
    /// From 100 to 900. 400 is regular and 700 is bold.
    pub font_weight: f32,
    pub italic: bool,
    pub letter_spacing: f32,
    /// The font decides without one.
    pub line_height: Option<f32>,
    /// Features of the font to turn on or off, as in CSS: `"tnum", "ss01" 0`.
    pub font_features: &'a str,
    /// Axes of a variable font to set, as in CSS: `"wdth" 80`.
    pub font_variations: &'a str,
    pub transform: Transform,
    pub color: Color,
    /// Fills the line behind the text.
    pub background: Option<Color>,
    pub decoration: Option<Decoration>,
    pub shadow: Option<Shadow>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub offset: Vec2,
    pub radius: f32,
}

/// A run, or a part of one, as it's shown.
#[derive(Clone, Copy)]
struct Piece<'a> {
    text: &'a str,
    style: &'a Style<'a>,
    view: Option<Size>,
    run: usize,
}

/// What Parley keeps with the letters: the run they're from, and the parts of its
/// style that only matter when drawing.
#[derive(Debug, Clone, PartialEq)]
struct Paint {
    run: usize,
    color: Color,
    background: Option<Color>,
    decoration: Option<Decoration>,
    shadow: Option<Shadow>,
}

impl Paint {
    fn new(style: &Style, run: usize) -> Self {
        Self {
            run,
            color: style.color,
            background: style.background,
            decoration: style.decoration,
            shadow: style.shadow,
        }
    }
}

impl Default for Paint {
    fn default() -> Self {
        Self::new(&Style::default(), 0)
    }
}

impl Default for Style<'_> {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: 14.0,
            font_weight: 400.0,
            italic: false,
            letter_spacing: 0.0,
            line_height: None,
            font_features: "",
            font_variations: "",
            transform: Transform::None,
            color: Color::BLACK,
            background: None,
            decoration: None,
            shadow: None,
        }
    }
}

/// The runs as they're shown.
fn pieces<'a>(runs: &'a [Run], texts: &'a [Cow<str>]) -> Vec<Piece<'a>> {
    runs.iter()
        .zip(texts)
        .enumerate()
        .map(|(index, (run, text))| Piece {
            text,
            style: &run.style,
            view: run.view,
            run: index,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paragraph {
    pub alignment: Alignment,
    /// Where the text is when it has more height than it needs.
    pub vertical_alignment: VerticalAlignment,
    /// `Auto` finds the direction of each paragraph on its own.
    pub direction: BaseDirection,
    /// How strict the rules for breaking lines in Chinese and Japanese are.
    pub line_break: LineBreak,
    /// Text with more lines is cut.
    pub max_lines: Option<NonZeroUsize>,
    pub ellipsize: Ellipsize,
    /// How much smaller letters may get, so that all lines fit in the height and
    /// aren't too many. They don't at 1.
    pub min_scale: f32,
    /// Whether text without any letters still has a line, for the cursor to be in.
    pub keeps_empty_line: bool,
}

impl Default for Paragraph {
    fn default() -> Self {
        Self {
            alignment: Alignment::default(),
            vertical_alignment: VerticalAlignment::default(),
            direction: BaseDirection::default(),
            line_break: LineBreak::default(),
            max_lines: None,
            ellipsize: Ellipsize::default(),
            min_scale: 1.0,
            keeps_empty_line: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VerticalAlignment {
    #[default]
    Top,
    Center,
    Bottom,
}

/// How to cut text that has too many lines. All but the last one stay whole.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ellipsize {
    /// The last line ends with an ellipsis.
    #[default]
    Tail,
    /// It starts with an ellipsis, followed by the end of the text.
    Head,
    /// It has an ellipsis between its start and the end of the text.
    Middle,
    /// It's cut at the edge, even through a letter.
    Clip,
}

/// The space a layout has, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min_width: f32,
    /// Lines wrap at this width. Can be infinite.
    pub max_width: f32,
    /// Only matters to align text vertically. It isn't a part of its height.
    pub min_height: f32,
    /// Only matters for letters that can get smaller. Can be infinite.
    pub max_height: f32,
    /// How many physical pixels a logical one is. Sizes are rounded up to whole
    /// physical pixels.
    pub scale: f32,
}

/// Text broken into lines, ready to be drawn.
#[derive(Clone)]
pub struct TextLayout {
    text: String,
    blocks: Vec<Block>,
    width: f32,
    height: f32,
    /// Where the first line starts.
    top: f32,
}

/// Lines that are laid out together. The last line of a text that's cut is on
/// its own, and so are paragraphs that go another way.
#[derive(Clone)]
struct Block {
    /// Where it starts in the text.
    start: usize,
    layout: Layout<Paint>,
    breaks: Breaks,
    y: f32,
}

#[derive(Clone, Copy)]
enum Breaks {
    AtWidth,
    /// The same, but only this many lines are made.
    First(usize),
    Never,
}

impl TextLayout {
    /// The text it shows, which is shorter than the original if it was cut.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    /// The height of its lines, which can be less than what it was told to fill.
    pub fn content_height(&self) -> f32 {
        self.blocks.iter().map(|block| block.layout.height()).sum()
    }

    pub fn line_count(&self) -> usize {
        self.blocks.iter().map(|block| block.layout.len()).sum()
    }
}

impl fmt::Debug for TextLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextLayout")
            .field("text", &self.text)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

const ROUNDING_ERROR: f32 = 0.001;

/// How exactly to fit the font size, in logical pixels.
const FONT_SIZE_STEP: f32 = 0.25;

/// The fonts and scratch space for laying out text. Creating one loads the
/// system's font list, so keep it and reuse it.
#[derive(Default)]
pub struct TextContext {
    fonts: Fonts,
    layouts: LayoutContext<Paint>,
}

/// A part of a text that's laid out together, and where it starts.
struct Part {
    start: usize,
    layout: Layout<Paint>,
}

impl TextContext {
    /// Has an app's fonts too, besides the system's.
    pub fn new(fonts: &[FontFile]) -> Self {
        let mut context = Self::default();
        for font in fonts {
            context.fonts.add(font);
        }
        context
    }

    pub fn layout(&mut self, runs: &[Run], paragraph: Paragraph, bounds: Bounds) -> TextLayout {
        let parts = self.break_text(runs, &paragraph, bounds);
        if paragraph.min_scale >= 1.0 || fits(&parts, &paragraph, bounds) {
            return self.arrange(runs, parts, paragraph, bounds);
        }

        // Look for the largest size that fits, in small steps.
        let largest = runs.iter().map(|run| run.style.font_size);
        let steps = largest.fold(0.0, f32::max) / FONT_SIZE_STEP;
        let last = ((1.0 - paragraph.min_scale) * steps).ceil() as usize;
        let scaled = |step: usize| -> Vec<_> {
            let scale = (1.0 - step as f32 / steps).max(paragraph.min_scale);
            runs.iter().map(|run| run.scaled(scale)).collect()
        };
        let (mut too_large, mut smallest) = (0, last);
        while smallest - too_large > 1 {
            let middle = usize::midpoint(too_large, smallest);
            let parts = self.break_text(&scaled(middle), &paragraph, bounds);
            if fits(&parts, &paragraph, bounds) {
                smallest = middle;
            } else {
                too_large = middle;
            }
        }
        let runs = scaled(smallest);
        let parts = self.break_text(&runs, &paragraph, bounds);
        self.arrange(&runs, parts, paragraph, bounds)
    }

    /// Makes all lines of a text, however many there are.
    fn break_text(&mut self, runs: &[Run], paragraph: &Paragraph, bounds: Bounds) -> Vec<Part> {
        let texts = transform::transform(runs);
        let pieces = pieces(runs, &texts);
        let text = texts.concat();
        if text.is_empty() && !paragraph.keeps_empty_line {
            return Vec::new();
        }
        let parts = match paragraph.direction {
            BaseDirection::Auto => direction::split(&text),
            direction => vec![(0..text.len(), direction)],
        };
        let is_whole = parts.len() == 1;
        parts
            .into_iter()
            .map(|(range, direction)| {
                let start = range.start;
                let mut layout = if is_whole {
                    self.shape(&pieces, &text, direction, paragraph.line_break)
                } else {
                    let pieces = cut::slice(&pieces, range.clone());
                    self.shape(&pieces, &text[range], direction, paragraph.line_break)
                };
                layout.set_alignment(paragraph.alignment, AlignmentOptions::default());
                break_lines(&mut layout, Breaks::AtWidth, bounds.max_width);
                Part { start, layout }
            })
            .collect()
    }

    /// Cuts lines that are too many, and puts the others in their place.
    fn arrange(
        &mut self,
        runs: &[Run],
        mut parts: Vec<Part>,
        paragraph: Paragraph,
        bounds: Bounds,
    ) -> TextLayout {
        let texts = transform::transform(runs);
        let pieces = pieces(runs, &texts);
        let mut text = texts.concat();
        if parts.is_empty() {
            return TextLayout {
                text,
                blocks: Vec::new(),
                width: bounds.min_width,
                height: 0.0,
                top: 0.0,
            };
        }

        // How to make the last lines that are shown.
        let mut breaks = Breaks::AtWidth;
        let mut cut_line = None;
        let max_lines = paragraph.max_lines.map(NonZeroUsize::get);
        if let Some(max_lines) = max_lines
            && line_count(&parts) > max_lines
        {
            // Find the last line that's shown.
            let (mut index, mut last) = (0, max_lines - 1);
            while last >= parts[index].layout.len() {
                last -= parts[index].layout.len();
                index += 1;
            }
            let Part { start, layout } = &parts[index];
            let line = layout.get(last).unwrap().text_range();
            let line = start + line.start..start + line.end;
            // Blank space at the end can go without a trace.
            let visible = text.trim_end();
            if line.end >= visible.len() {
                text.truncate(line.end);
                breaks = Breaks::First(last + 1);
            } else {
                let mut cut = self.cut(
                    &pieces,
                    visible,
                    &parts,
                    (index, last),
                    &paragraph,
                    bounds.max_width,
                );
                cut.layout
                    .set_alignment(paragraph.alignment, AlignmentOptions::default());
                text.replace_range(line.start.., &cut.text);
                cut_line = Some(Block {
                    start: line.start,
                    layout: cut.layout,
                    breaks: Breaks::Never,
                    y: 0.0,
                });
                breaks = Breaks::First(last);
            }
            parts.truncate(index + 1);
        }

        let last = parts.len() - 1;
        let mut blocks: Vec<_> = parts
            .into_iter()
            .enumerate()
            .map(|(index, Part { start, layout })| Block {
                start,
                layout,
                breaks: if index == last {
                    breaks
                } else {
                    Breaks::AtWidth
                },
                y: 0.0,
            })
            .collect();
        match breaks {
            Breaks::First(0) => {
                blocks.pop();
            }
            Breaks::First(_) => break_lines(&mut blocks[last].layout, breaks, bounds.max_width),
            _ => {}
        }
        blocks.extend(cut_line);

        let longest = blocks
            .iter()
            .map(|block| block.layout.width())
            .fold(0.0, f32::max);
        // The margin makes sure that the text fits in its own width despite
        // rounding errors.
        let width = round_up(longest + ROUNDING_ERROR, bounds.scale)
            .min(bounds.max_width)
            .max(bounds.min_width);
        // Lines are aligned within the width they were broken at. Breaking them
        // again at the final width gives the same lines.
        let mut height = 0.0;
        for Block {
            layout, breaks, y, ..
        } in &mut blocks
        {
            let is_moved = match paragraph.alignment {
                Alignment::Left => false,
                Alignment::Start => layout.is_rtl(),
                _ => true,
            };
            if is_moved && (width != bounds.max_width || matches!(breaks, Breaks::Never)) {
                break_lines(layout, *breaks, width);
            }
            *y = height;
            height += layout.height();
        }
        let height = round_up(height - ROUNDING_ERROR, bounds.scale);

        let free = (bounds.min_height - height).max(0.0);
        let top = match paragraph.vertical_alignment {
            VerticalAlignment::Top => 0.0,
            VerticalAlignment::Center => free / 2.0,
            VerticalAlignment::Bottom => free,
        };
        for block in &mut blocks {
            block.y += top;
        }
        TextLayout {
            text,
            blocks,
            width,
            height,
            top,
        }
    }

    /// Finds the glyphs for the text. It still has to be broken into lines.
    fn shape(
        &mut self,
        pieces: &[Piece],
        text: &str,
        direction: BaseDirection,
        line_break: LineBreak,
    ) -> Layout<Paint> {
        let has_emoji = fonts::may_have_emoji(text);
        if has_emoji {
            self.fonts.prefer_color_emoji(fonts::DEFAULT);
        }
        let families: Vec<_> = pieces
            .iter()
            .map(|piece| {
                let family = piece.style.font_family.map(fonts::parse_family);
                if let Some(FontFamilyName::Generic(generic)) = family
                    && has_emoji
                {
                    self.fonts.prefer_color_emoji(generic);
                }
                let default = FontFamilyName::Generic(fonts::DEFAULT);
                family.into_iter().chain([default]).collect::<Vec<_>>()
            })
            .collect();

        // The layout doesn't depend on the window's scale, so it isn't rounded
        // to whole pixels here. Baselines are when drawing.
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts.context, text, 1.0, false);
        builder.set_base_direction(direction);
        // Parley makes every line at least as tall as the default style, like CSS.
        // React Native's lines are only as tall as their own text.
        builder.push_default(StyleProperty::FontSize(0.0));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(0.0)));
        // Words that are longer than a line can break anywhere.
        builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        if line_break != LineBreak::default() {
            builder.push_default(StyleProperty::LineBreak(line_break));
            // The others are only for text that's known to be Japanese.
            if text.contains(is_kana) {
                builder.push_default(StyleProperty::Locale(Language::parse("ja").ok()));
            }
        }
        let mut start = 0;
        for (piece, families) in pieces.iter().zip(&families) {
            let Piece { style, run, .. } = *piece;
            let range = start..start + piece.text.len();
            start = range.end;
            let mut push = |property| {
                if text.is_empty() {
                    builder.push_default(property);
                } else {
                    builder.push(property, range.clone());
                }
            };

            push(StyleProperty::FontFamily(FontFamily::from(&families[..])));
            push(StyleProperty::FontSize(style.font_size));
            push(StyleProperty::FontWeight(FontWeight::new(
                style.font_weight,
            )));
            if style.italic {
                push(StyleProperty::FontStyle(FontStyle::Italic));
            }
            push(StyleProperty::LetterSpacing(style.letter_spacing));
            push(StyleProperty::LineHeight(
                style
                    .line_height
                    .map_or(LineHeight::NORMAL, LineHeight::Absolute),
            ));
            if !style.font_features.is_empty() {
                push(StyleProperty::FontFeatures(style.font_features.into()));
            }
            if !style.font_variations.is_empty() {
                push(StyleProperty::FontVariations(style.font_variations.into()));
            }
            push(StyleProperty::Brush(Paint::new(style, run)));
            if let Some(size) = piece.view {
                builder.push_inline_box(InlineBox {
                    id: run as u64,
                    index: range.start,
                    width: size.width as f32,
                    height: size.height as f32,
                    baseline: None,
                    vertical_align: VerticalAlign::default(),
                });
            }
        }
        builder.build(text)
    }
}

fn is_kana(character: char) -> bool {
    matches!(character, '\u{3041}'..='\u{30ff}')
}

fn line_count(parts: &[Part]) -> usize {
    parts.iter().map(|part| part.layout.len()).sum()
}

fn fits(parts: &[Part], paragraph: &Paragraph, bounds: Bounds) -> bool {
    let max_lines = paragraph.max_lines.map_or(usize::MAX, NonZeroUsize::get);
    let height: f32 = parts.iter().map(|part| part.layout.height()).sum();
    line_count(parts) <= max_lines && height <= bounds.max_height + ROUNDING_ERROR
}

fn break_lines(layout: &mut Layout<Paint>, breaks: Breaks, width: f32) {
    // Parley's way to say that there's no limit.
    let width = width.min(f32::MAX);
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width);
    lines.state_mut().set_line_max_advance(width);
    match breaks {
        Breaks::AtWidth => lines.break_remaining(width),
        Breaks::First(count) => {
            for _ in 0..count {
                lines.break_next();
            }
            lines.finish();
        }
        Breaks::Never => {
            lines.break_next_with_length(u32::MAX);
            lines.finish();
        }
    }
}

/// Rounds up to whole physical pixels.
fn round_up(length: f32, scale: f32) -> f32 {
    (length * scale).ceil() / scale
}
