//! Text layout, as React Native's C++ sees it.

use std::sync::{Arc, Mutex};

use ::text::{Alignment, Bounds, Run, Style, TextLayout};
use peniko::Color;

use crate::ffi::{TextAlignment, TextRun};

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
        alignment: TextAlignment,
        min_width: f32,
        max_width: f32,
        scale: f32,
    ) -> Box<LayoutHandle> {
        let runs: Vec<_> = runs.iter().map(to_run).collect();
        let alignment = match alignment {
            TextAlignment::End => Alignment::End,
            TextAlignment::Left => Alignment::Left,
            TextAlignment::Center => Alignment::Center,
            TextAlignment::Right => Alignment::Right,
            TextAlignment::Justified => Alignment::Justify,
            _ => Alignment::Start,
        };
        let bounds = Bounds {
            min_width,
            max_width,
            scale,
        };
        let layout = self.0.lock().unwrap().layout(&runs, alignment, bounds);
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
}

fn to_run(run: &TextRun) -> Run<'_> {
    let [a, r, g, b] = run.color.to_be_bytes();
    Run {
        text: &run.text,
        style: Style {
            font_family: (!run.font_family.is_empty()).then_some(&run.font_family),
            font_size: run.font_size,
            font_weight: run.font_weight.into(),
            italic: run.italic,
            letter_spacing: run.letter_spacing,
            line_height: (run.line_height > 0.0).then_some(run.line_height),
            color: Color::from_rgba8(r, g, b, a),
        },
    }
}
