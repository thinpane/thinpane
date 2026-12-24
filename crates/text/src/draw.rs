use anyrender::{AntiAliasing, Glyph, GlyphPixelSnap, PaintScene};
use kurbo::{Affine, Rect, Vec2};
use parley::{Layout, PositionedLayoutItem};
use peniko::{Brush, BrushRef, Fill};

use crate::{Block, Breaks, TextLayout};

impl TextLayout {
    pub fn draw(&self, scene: &mut impl PaintScene, transform: Affine) {
        for Block { layout, breaks, y } in &self.blocks {
            let transform = transform * Affine::translate((0.0, f64::from(*y)));
            // Only the edges of the line cut it: letters can be taller than it.
            let is_clipped = matches!(breaks, Breaks::Never) && layout.width() > self.width;
            if is_clipped {
                let height = f64::from(layout.height());
                let area = Rect::new(0.0, -height, self.width.into(), height * 2.0);
                scene.push_clip_layer(Fill::NonZero, transform, &area);
            }
            draw_lines(layout, scene, transform);
            if is_clipped {
                scene.pop_layer();
            }
        }
    }
}

fn draw_lines(layout: &Layout<Brush>, scene: &mut impl PaintScene, transform: Affine) {
    for item in layout.lines().flat_map(|line| line.items()) {
        let PositionedLayoutItem::GlyphRun(glyphs) = item else {
            continue;
        };
        let run = glyphs.run();
        // For fonts without a bold or an italic of their own.
        let synthesis = run.synthesis();
        let embolden = if synthesis.embolden() {
            let amount = f64::from(run.font_size()) / 48.0;
            Vec2::new(amount, amount)
        } else {
            Vec2::ZERO
        };
        let skew = synthesis
            .skew()
            .map(|degrees| Affine::skew(-f64::from(degrees).to_radians().tan(), 0.0));
        scene.draw_glyphs(
            run.font(),
            run.font_size(),
            GlyphPixelSnap::Baseline,
            bytemuck::cast_slice(run.normalized_coords()),
            embolden,
            Fill::NonZero,
            BrushRef::from(&glyphs.style().brush),
            1.0,
            transform,
            skew,
            glyphs.positioned_glyphs().map(|glyph| Glyph {
                id: glyph.id,
                x: glyph.x,
                y: glyph.y,
            }),
            AntiAliasing::Enabled,
        );
    }
}
