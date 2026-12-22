use anyrender::{AntiAliasing, Glyph, GlyphPixelSnap, PaintScene};
use kurbo::{Affine, Vec2};
use parley::{FontContext, Layout, LayoutContext, PositionedLayoutItem, StyleProperty};
use peniko::{Brush, BrushRef, Color, Fill};

/// The fonts and scratch space for laying out text. Creating one loads the
/// system's font list, so keep it and reuse it.
#[derive(Default)]
pub struct TextContext {
    fonts: FontContext,
    layouts: LayoutContext<Brush>,
}

impl TextContext {
    /// Lays out text in logical pixels, wrapping it at `max_width`.
    pub fn layout(
        &mut self,
        text: &str,
        font_size: f32,
        color: Color,
        max_width: Option<f32>,
    ) -> Layout<Brush> {
        // The layout doesn't depend on the window's scale, so it isn't rounded
        // to whole pixels here. Baselines are when drawing.
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontSize(font_size));
        builder.push_default(StyleProperty::Brush(color.into()));
        let mut layout = builder.build(text);
        layout.break_all_lines(max_width);
        layout
    }
}

pub fn draw_text(scene: &mut impl PaintScene, layout: &Layout<Brush>, transform: Affine) {
    for item in layout.lines().flat_map(|line| line.items()) {
        let PositionedLayoutItem::GlyphRun(glyphs) = item else {
            continue;
        };
        let run = glyphs.run();
        scene.draw_glyphs(
            run.font(),
            run.font_size(),
            GlyphPixelSnap::Baseline,
            bytemuck::cast_slice(run.normalized_coords()),
            Vec2::ZERO,
            Fill::NonZero,
            BrushRef::from(&glyphs.style().brush),
            1.0,
            transform,
            None,
            glyphs.positioned_glyphs().map(|glyph| Glyph {
                id: glyph.id,
                x: glyph.x,
                y: glyph.y,
            }),
            AntiAliasing::Enabled,
        );
    }
}
