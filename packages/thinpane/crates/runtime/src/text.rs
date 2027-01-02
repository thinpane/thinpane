//! Text layout, as React Native's C++ sees it.

use std::{
    fmt,
    num::NonZeroUsize,
    ops::Range,
    sync::{Arc, Mutex},
};

use peniko::{
    Color,
    kurbo::{Point, Size, Vec2},
};
use thinpane_text::{
    Alignment, BaseDirection, Bounds, Decoration, Ellipsize, FontFile, Glyphs, Line, LineBreak,
    LineStyle, Paragraph, Run, Shadow, Style, TextLayout, Transform, VerticalAlignment,
    follow_change,
};

use crate::ffi::{
    self, EllipsizeMode, TextAlignment, TextAlignmentVertical, TextBounds, TextDecorationStyle,
    TextLine, TextParagraph, TextRun, TextTransform, TextView, WritingDirection,
};

/// The fonts that text is laid out with. React Native does that on any thread.
#[derive(Clone)]
pub struct TextContext(Arc<Mutex<thinpane_text::TextContext>>);

impl fmt::Debug for TextContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextContext").finish_non_exhaustive()
    }
}

pub struct LayoutHandle(pub Arc<TextLayout>);

impl TextContext {
    pub(crate) fn new(fonts: &[FontFile]) -> Self {
        Self(Arc::new(Mutex::new(thinpane_text::TextContext::new(fonts))))
    }

    /// Lays out what's in a `TextInput`. All of it is there to be edited, in lines that
    /// are as long as the bounds allow. The runs are styles and the length of the text
    /// that has each. An input method hasn't finished what's `unfinished`.
    pub fn layout_input<'a>(
        &self,
        text: &str,
        unfinished: Range<usize>,
        runs: impl IntoIterator<Item = (&'a TextRun, usize)>,
        paragraph: &TextParagraph,
        bounds: Bounds,
    ) -> TextLayout {
        let mut parts = Vec::new();
        let mut start = 0;
        for (style, length) in runs {
            let style = Style {
                // It would have other letters than what was typed.
                transform: Transform::None,
                ..to_run(style).style
            };
            let underlined = Style {
                decoration: Some(Decoration {
                    underline: true,
                    strikethrough: false,
                    style: LineStyle::Solid,
                    color: style.color,
                }),
                ..style.clone()
            };
            let end = start + length;
            let from = unfinished.start.clamp(start, end);
            let to = unfinished.end.clamp(from, end);
            parts.extend([
                Run::text(&text[start..from], style.clone()),
                Run::text(&text[from..to], underlined),
                Run::text(&text[to..end], style),
            ]);
            start = end;
        }
        // Without any text, a line is as tall as the first style's.
        if text.is_empty() {
            parts.truncate(1);
        } else {
            parts.retain(|part| !part.text.is_empty());
        }
        let paragraph = Paragraph {
            max_lines: None,
            min_scale: 1.0,
            keeps_empty_line: true,
            ..to_paragraph(paragraph, 1.0)
        };
        self.0.lock().unwrap().layout(&parts, paragraph, bounds)
    }

    /// Lays out text that isn't the app's.
    pub fn layout_text(&self, text: &str, style: Style, max_width: f32, scale: f32) -> TextLayout {
        self.layout_paragraph(text, style, Paragraph::default(), max_width, scale)
    }

    /// The same in a single line, which ends with an ellipsis if it's too long.
    pub fn layout_title(&self, text: &str, style: Style, max_width: f32, scale: f32) -> TextLayout {
        let paragraph = Paragraph {
            max_lines: NonZeroUsize::new(1),
            ..Paragraph::default()
        };
        self.layout_paragraph(text, style, paragraph, max_width, scale)
    }

    fn layout_paragraph(
        &self,
        text: &str,
        style: Style,
        paragraph: Paragraph,
        max_width: f32,
        scale: f32,
    ) -> TextLayout {
        let bounds = Bounds {
            min_width: 0.0,
            max_width,
            min_height: 0.0,
            max_height: f32::INFINITY,
            scale,
        };
        let runs = [Run::text(text, style)];
        self.0.lock().unwrap().layout(&runs, paragraph, bounds)
    }

    /// Lays out text in a single line, for components that draw it themselves.
    pub fn line(&self, text: &str, style: &Style) -> Line {
        self.0.lock().unwrap().line(text, style)
    }

    /// The same, to draw it as text.
    pub fn glyphs(&self, text: &str, style: &Style) -> Vec<Glyphs> {
        self.0.lock().unwrap().glyphs(text, style)
    }

    pub(crate) fn layout(
        &self,
        runs: &[TextRun],
        paragraph: TextParagraph,
        bounds: TextBounds,
    ) -> Box<LayoutHandle> {
        let largest = runs.iter().map(|run| run.font_size).fold(0.0, f32::max);
        let min_font_size = paragraph
            .min_font_size
            .max(paragraph.min_font_scale * largest);
        let min_scale = if paragraph.fits && min_font_size < largest {
            min_font_size / largest
        } else {
            1.0
        };
        let runs: Vec<_> = runs.iter().map(to_run).collect();
        let paragraph = to_paragraph(&paragraph, min_scale);
        let bounds = Bounds {
            min_width: bounds.min_width,
            max_width: bounds.max_width,
            min_height: bounds.min_height,
            max_height: bounds.max_height,
            scale: bounds.scale,
        };
        let layout = self.0.lock().unwrap().layout(&runs, paragraph, bounds);
        Box::new(LayoutHandle(Arc::new(layout)))
    }
}

impl LayoutHandle {
    pub fn width(&self) -> f32 {
        self.0.width()
    }

    pub fn height(&self) -> f32 {
        self.0.height()
    }

    pub fn lines(&self) -> Vec<TextLine> {
        let lines = self.0.lines().into_iter();
        lines
            .map(|line| TextLine {
                text: line.text.to_owned(),
                x: line.frame.x0 as f32,
                y: line.frame.y0 as f32,
                width: line.frame.width() as f32,
                height: line.frame.height() as f32,
                ascender: line.ascender as f32,
                descender: line.descender as f32,
                cap_height: line.cap_height as f32,
                x_height: line.x_height as f32,
            })
            .collect()
    }

    pub fn views(&self) -> Vec<TextView> {
        let views = self.0.views();
        views
            .map(|(run, frame)| TextView {
                run,
                x: frame.x0 as f32,
                y: frame.y0 as f32,
                width: frame.width() as f32,
                height: frame.height() as f32,
            })
            .collect()
    }

    pub fn run_at(&self, x: f32, y: f32) -> isize {
        let run = self.0.run_at(Point::new(x.into(), y.into()));
        run.map_or(-1, |run| run as isize)
    }
}

pub fn change_runs(runs: &[String], text: &str) -> Vec<String> {
    let mut lengths: Vec<_> = runs.iter().map(String::len).collect();
    follow_change(&mut lengths, &runs.concat(), text, 0);
    let mut start = 0;
    lengths
        .into_iter()
        .map(|length| {
            let part = &text[start..start + length];
            start += length;
            part.to_owned()
        })
        .collect()
}

fn to_paragraph(paragraph: &TextParagraph, min_scale: f32) -> Paragraph {
    Paragraph {
        alignment: match paragraph.alignment {
            TextAlignment::Center => Alignment::Center,
            TextAlignment::Right => Alignment::Right,
            TextAlignment::Justified => Alignment::Justify,
            _ => Alignment::Left,
        },
        vertical_alignment: match paragraph.vertical_alignment {
            TextAlignmentVertical::Center => VerticalAlignment::Center,
            TextAlignmentVertical::Bottom => VerticalAlignment::Bottom,
            _ => VerticalAlignment::Top,
        },
        direction: match paragraph.direction {
            WritingDirection::LeftToRight => BaseDirection::Ltr,
            WritingDirection::RightToLeft => BaseDirection::Rtl,
            _ => BaseDirection::Auto,
        },
        line_break: match paragraph.line_break {
            ffi::LineBreak::Normal => LineBreak::Normal,
            ffi::LineBreak::Loose => LineBreak::Loose,
            _ => LineBreak::Strict,
        },
        max_lines: NonZeroUsize::new(paragraph.max_lines),
        ellipsize: match paragraph.ellipsize_mode {
            EllipsizeMode::Head => Ellipsize::Head,
            EllipsizeMode::Middle => Ellipsize::Middle,
            EllipsizeMode::Clip => Ellipsize::Clip,
            _ => Ellipsize::Tail,
        },
        min_scale,
        keeps_empty_line: false,
    }
}

fn to_run(run: &TextRun) -> Run<'_> {
    let color = |argb: u32| {
        let [a, r, g, b] = argb.to_be_bytes();
        Color::from_rgba8(r, g, b, a).multiply_alpha(run.opacity)
    };
    let visible = |argb| Some(color(argb)).filter(|color| color.components[3] > 0.0);
    let transform = match run.transform {
        TextTransform::Uppercase => Transform::Uppercase,
        TextTransform::Lowercase => Transform::Lowercase,
        TextTransform::Capitalize => Transform::Capitalize,
        _ => Transform::None,
    };
    let line_style = match run.decoration_style {
        TextDecorationStyle::Double => LineStyle::Double,
        TextDecorationStyle::Dotted => LineStyle::Dotted,
        TextDecorationStyle::Dashed => LineStyle::Dashed,
        TextDecorationStyle::Wavy => LineStyle::Wavy,
        _ => LineStyle::Solid,
    };
    let decoration = Decoration {
        underline: run.underline,
        strikethrough: run.strikethrough,
        style: line_style,
        color: color(run.decoration_color),
    };
    let offset = Vec2::new(run.shadow_offset.x.into(), run.shadow_offset.y.into());
    let has_shadow = offset != Vec2::ZERO || run.shadow_radius > 0.0;
    let shadow_color = visible(run.shadow_color).filter(|_| has_shadow);
    let style = Style {
        font_family: (!run.font_family.is_empty()).then_some(&run.font_family),
        font_size: run.font_size,
        font_weight: run.font_weight.into(),
        italic: run.italic,
        letter_spacing: run.letter_spacing,
        line_height: (run.line_height > 0.0).then_some(run.line_height),
        font_features: &run.font_features,
        font_variations: "",
        transform,
        color: color(run.color),
        background: visible(run.background_color),
        decoration: (run.underline || run.strikethrough).then_some(decoration),
        shadow: shadow_color.map(|color| Shadow {
            color,
            offset,
            radius: run.shadow_radius,
        }),
    };
    if run.is_view {
        let size = Size::new(run.view_width.into(), run.view_height.into());
        Run::view(size, style)
    } else {
        Run::text(&run.text, style)
    }
}
