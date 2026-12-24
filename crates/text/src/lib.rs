//! Text layout and drawing. The same layout measures text and draws it.

mod cut;
mod draw;
mod fonts;

use std::{fmt, num::NonZeroUsize};

use parley::{
    AlignmentOptions, BaseDirection, FontFamily, FontFamilyName, FontStyle, FontWeight,
    GenericFamily, Layout, LayoutContext, LineHeight, StyleProperty,
};
use peniko::{Brush, Color};

pub use parley::Alignment;

use fonts::Fonts;

/// Text with a single style.
#[derive(Debug, Clone, PartialEq)]
pub struct Run<'a> {
    pub text: &'a str,
    pub style: Style<'a>,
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
    pub color: Color,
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
            color: Color::BLACK,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Paragraph {
    pub alignment: Alignment,
    /// Text with more lines is cut.
    pub max_lines: Option<NonZeroUsize>,
    pub ellipsize: Ellipsize,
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
}

/// Lines that are laid out together. The last line of a text that's cut is on
/// its own.
#[derive(Clone)]
struct Block {
    layout: Layout<Brush>,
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

/// The fonts and scratch space for laying out text. Creating one loads the
/// system's font list, so keep it and reuse it.
#[derive(Default)]
pub struct TextContext {
    fonts: Fonts,
    layouts: LayoutContext<Brush>,
}

impl TextContext {
    pub fn layout(&mut self, runs: &[Run], paragraph: Paragraph, bounds: Bounds) -> TextLayout {
        let mut text: String = runs.iter().map(|run| run.text).collect();
        if text.is_empty() {
            return TextLayout {
                text,
                blocks: Vec::new(),
                width: bounds.min_width,
                height: 0.0,
            };
        }

        let mut layout = self.shape(runs, &text, BaseDirection::Auto);
        let is_rtl = layout.is_rtl();
        layout.set_alignment(paragraph.alignment, AlignmentOptions::default());
        break_lines(&mut layout, Breaks::AtWidth, bounds.max_width);

        let mut blocks = Vec::with_capacity(1);
        let mut add = |layout, breaks| {
            blocks.push(Block {
                layout,
                breaks,
                y: 0.0,
            });
        };
        match paragraph.max_lines.map(NonZeroUsize::get) {
            Some(max_lines) if layout.len() > max_lines => {
                let last = max_lines - 1;
                let line = layout.get(last).unwrap().text_range();
                // Blank space at the end can go without a trace.
                let visible = text.trim_end();
                if line.end >= visible.len() {
                    text.truncate(line.end);
                    break_lines(&mut layout, Breaks::First(max_lines), bounds.max_width);
                    add(layout, Breaks::First(max_lines));
                } else {
                    let ellipsize = paragraph.ellipsize;
                    let mut cut =
                        self.cut(runs, visible, &layout, last, ellipsize, bounds.max_width);
                    cut.layout
                        .set_alignment(paragraph.alignment, AlignmentOptions::default());
                    text.replace_range(line.start.., &cut.text);
                    if last > 0 {
                        break_lines(&mut layout, Breaks::First(last), bounds.max_width);
                        add(layout, Breaks::First(last));
                    }
                    add(cut.layout, Breaks::Never);
                }
            }
            _ => add(layout, Breaks::AtWidth),
        }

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
        let is_moved = paragraph.alignment != Alignment::Start || is_rtl;
        let mut height = 0.0;
        for Block { layout, breaks, y } in &mut blocks {
            if is_moved && (width != bounds.max_width || matches!(breaks, Breaks::Never)) {
                break_lines(layout, *breaks, width);
            }
            *y = height;
            height += layout.height();
        }
        TextLayout {
            text,
            blocks,
            width,
            height: round_up(height - ROUNDING_ERROR, bounds.scale),
        }
    }

    /// Finds the glyphs for the text. It still has to be broken into lines.
    fn shape(&mut self, runs: &[Run], text: &str, direction: BaseDirection) -> Layout<Brush> {
        let has_emoji = fonts::may_have_emoji(text);
        if has_emoji {
            self.fonts.prefer_color_emoji(GenericFamily::SansSerif);
        }
        let families: Vec<_> = runs
            .iter()
            .map(|run| {
                let family = run.style.font_family.map(fonts::parse_family);
                if let Some(FontFamilyName::Generic(generic)) = family
                    && has_emoji
                {
                    self.fonts.prefer_color_emoji(generic);
                }
                let default = FontFamilyName::Generic(GenericFamily::SansSerif);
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
        let mut start = 0;
        for (Run { text, style }, families) in runs.iter().zip(&families) {
            let range = start..start + text.len();
            start = range.end;
            let mut push = |property| builder.push(property, range.clone());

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
            push(StyleProperty::Brush(style.color.into()));
        }
        builder.build(text)
    }
}

fn break_lines(layout: &mut Layout<Brush>, breaks: Breaks, width: f32) {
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
