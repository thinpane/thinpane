//! Text layout and drawing. The same layout measures text and draws it.

mod draw;
mod fonts;

use std::fmt;

use parley::{
    AlignmentOptions, FontFamily, FontFamilyName, FontStyle, FontWeight, GenericFamily, Layout,
    LayoutContext, LineHeight, StyleProperty,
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
    layout: Layout<Brush>,
    width: f32,
    height: f32,
}

impl TextLayout {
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
        self.layout.len()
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
    pub fn layout(&mut self, runs: &[Run], alignment: Alignment, bounds: Bounds) -> TextLayout {
        let text: String = runs.iter().map(|run| run.text).collect();
        let has_emoji = fonts::may_have_emoji(&text);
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
            .ranged_builder(&mut self.fonts.context, &text, 1.0, false);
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
        let mut layout = builder.build(&text);
        if text.is_empty() {
            return TextLayout {
                text,
                layout,
                width: bounds.min_width,
                height: 0.0,
            };
        }

        layout.set_alignment(alignment, AlignmentOptions::default());
        layout.break_all_lines(bounds.max_width.is_finite().then_some(bounds.max_width));
        // The margin makes sure that the text fits in its own width despite
        // rounding errors.
        let width = round_up(layout.width() + ROUNDING_ERROR, bounds.scale)
            .min(bounds.max_width)
            .max(bounds.min_width);
        // Lines are aligned within the width they were broken at. Breaking them
        // again at the final width gives the same lines.
        if width != bounds.max_width && (alignment != Alignment::Start || layout.is_rtl()) {
            layout.break_all_lines(Some(width));
        }
        TextLayout {
            text,
            width,
            height: round_up(layout.height() - ROUNDING_ERROR, bounds.scale),
            layout,
        }
    }
}

/// Rounds up to whole physical pixels.
fn round_up(length: f32, scale: f32) -> f32 {
    (length * scale).ceil() / scale
}
