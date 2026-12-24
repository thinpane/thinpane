//! Text layout, as React Native's C++ sees it.

use std::{
    num::NonZeroUsize,
    sync::{Arc, Mutex},
};

use ::text::{
    Alignment, Bounds, Decoration, Ellipsize, LineStyle, Paragraph, Run, Shadow, Style, TextLayout,
    Transform,
};
use peniko::{
    Color,
    kurbo::{Point, Size, Vec2},
};

use crate::ffi::{
    EllipsizeMode, TextAlignment, TextDecorationStyle, TextParagraph, TextRun, TextTransform,
    TextView,
};

/// React Native measures text on any thread.
#[derive(Default)]
pub struct TextContext(Mutex<::text::TextContext>);

pub struct LayoutHandle(pub Arc<TextLayout>);

pub fn new_text_context() -> Box<TextContext> {
    Box::default()
}

impl TextContext {
    pub fn layout(
        &self,
        runs: &[TextRun],
        paragraph: TextParagraph,
        min_width: f32,
        max_width: f32,
        scale: f32,
    ) -> Box<LayoutHandle> {
        let runs: Vec<_> = runs.iter().map(to_run).collect();
        let alignment = match paragraph.alignment {
            TextAlignment::End => Alignment::End,
            TextAlignment::Left => Alignment::Left,
            TextAlignment::Center => Alignment::Center,
            TextAlignment::Right => Alignment::Right,
            TextAlignment::Justified => Alignment::Justify,
            _ => Alignment::Start,
        };
        let ellipsize = match paragraph.ellipsize_mode {
            EllipsizeMode::Head => Ellipsize::Head,
            EllipsizeMode::Middle => Ellipsize::Middle,
            EllipsizeMode::Clip => Ellipsize::Clip,
            _ => Ellipsize::Tail,
        };
        let paragraph = Paragraph {
            alignment,
            max_lines: NonZeroUsize::new(paragraph.max_lines),
            ellipsize,
        };
        let bounds = Bounds {
            min_width,
            max_width,
            scale,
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
