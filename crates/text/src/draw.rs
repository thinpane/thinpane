use std::{ops::Range, slice, sync::Arc};

use anyrender::{
    AntiAliasing, Glyph, GlyphPixelSnap, PaintScene,
    filters::{Filter, FilterEffect, color_transformation::ColorMatrix},
};
use kurbo::{Affine, Point, Rect, Size, Vec2};
use parley::{GlyphRun, Layout, PositionedLayoutItem};
use peniko::{BlendMode, Color, Fill};

use crate::{
    Block, Breaks, Decoration, Paint, Shadow, TextLayout,
    decoration::{self, Place},
};

/// What's drawn before the rest, so that a line never covers another one's text.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Backgrounds,
    Shadows,
    Text,
}

impl TextLayout {
    /// What it can cover. Letters can reach out of their line, but not by a whole
    /// line.
    pub fn bounds(&self) -> Rect {
        let size = Size::new(self.width.into(), self.height.into());
        let letters = size.to_rect().inflate(size.height, size.height);
        self.paints()
            .filter_map(|paint| paint.shadow)
            .fold(letters, |bounds, shadow| {
                bounds.union(Filter::region_for_bounds(letters, &[shadow.blur()]) + shadow.offset)
            })
    }

    pub fn draw(&self, scene: &mut impl PaintScene, transform: Affine) {
        if self.paints().any(|paint| paint.background.is_some()) {
            self.draw_layer(Layer::Backgrounds, scene, transform);
        }
        if self.paints().any(|paint| paint.shadow.is_some()) {
            self.draw_layer(Layer::Shadows, scene, transform);
        }
        self.draw_layer(Layer::Text, scene, transform);
    }

    fn paints(&self) -> impl Iterator<Item = &Paint> {
        self.blocks
            .iter()
            .flat_map(|block| block.layout.styles())
            .map(|style| &style.brush)
    }

    fn draw_layer(&self, layer: Layer, scene: &mut impl PaintScene, transform: Affine) {
        for Block { layout, breaks, y } in &self.blocks {
            let transform = transform * Affine::translate((0.0, f64::from(*y)));
            // Only the edges of the line cut it: letters can be taller than it.
            let is_clipped = matches!(breaks, Breaks::Never) && layout.width() > self.width;
            if is_clipped {
                let height = f64::from(layout.height());
                let area = Rect::new(0.0, -height, self.width.into(), height * 2.0);
                scene.push_clip_layer(Fill::NonZero, transform, &area);
            }
            for line in lines(layout) {
                match layer {
                    Layer::Backgrounds => line.draw_backgrounds(scene, transform),
                    Layer::Shadows => line.draw_shadows(scene, transform),
                    Layer::Text => draw_text(&line.runs, &line.visible, None, scene, transform),
                }
            }
            if is_clipped {
                scene.pop_layer();
            }
        }
    }
}

impl TextLayout {
    /// The run whose text is at a point, if any. An ellipsis is a part of the run
    /// next to it.
    pub fn run_at(&self, point: Point) -> Option<usize> {
        let mut blocks = self.blocks.iter().rev();
        let block = blocks.find(|block| point.y >= block.y.into())?;
        let y = point.y - f64::from(block.y);
        let line = lines(&block.layout).find(|line| (line.top..line.bottom).contains(&y))?;
        let run = line
            .runs
            .iter()
            .find(|run| visible_extent(slice::from_ref(run), &line.visible).contains(&point.x))?;
        Some(run.style().brush.run)
    }
}

impl Shadow {
    fn blur(&self) -> FilterEffect {
        // The same as a box's.
        FilterEffect::blur(self.radius / 2.0)
    }
}

type Runs<'a> = [GlyphRun<'a, Paint>];

struct Line<'a> {
    /// From left to right.
    runs: Vec<GlyphRun<'a, Paint>>,
    /// Where the text is, without the blank space that wrapping leaves at its end.
    visible: Range<f64>,
    top: f64,
    bottom: f64,
}

fn lines(layout: &Layout<Paint>) -> impl Iterator<Item = Line<'_>> {
    layout.lines().map(|line| {
        let runs: Vec<_> = line
            .items()
            .filter_map(|item| match item {
                PositionedLayoutItem::GlyphRun(run) => Some(run),
                PositionedLayoutItem::InlineBox(_) => None,
            })
            .collect();
        let metrics = line.metrics();
        let hanging = f64::from(metrics.hanging_advance);
        let mut visible = extent(&runs);
        if layout.is_rtl() {
            visible.start += hanging;
        } else {
            visible.end -= hanging;
        }
        Line {
            runs,
            visible,
            top: metrics.block_min_coord.into(),
            bottom: metrics.block_max_coord.into(),
        }
    })
}

impl Line<'_> {
    fn draw_backgrounds(&self, scene: &mut impl PaintScene, transform: Affine) {
        for (color, runs) in stretches(&self.runs, |paint| paint.background) {
            let x = visible_extent(runs, &self.visible);
            if x.is_empty() {
                continue;
            }
            let area = Rect::new(x.start, self.top, x.end, self.bottom);
            scene.fill(
                Fill::NonZero,
                transform,
                color,
                None,
                &to_whole_pixels(area, transform),
                AntiAliasing::Enabled,
            );
        }
    }

    fn draw_shadows(&self, scene: &mut impl PaintScene, transform: Affine) {
        for (shadow, runs) in stretches(&self.runs, |paint| paint.shadow) {
            let x = extent(runs);
            let height = self.bottom - self.top;
            let area = Rect::new(x.start, self.top, x.end, self.bottom).inflate(height, height);
            let effects = [in_one_color(shadow.color), shadow.blur()];
            let region = Filter::region_for_bounds(area, &effects);
            let transform = transform * Affine::translate(shadow.offset);
            scene.push_layer(
                Fill::NonZero,
                BlendMode::default(),
                1.0,
                transform,
                &region,
                Some(Arc::new(Filter::linear_list(effects, area))),
                None,
            );
            // The filter gives it the shadow's color.
            draw_text(runs, &self.visible, Some(Color::BLACK), scene, transform);
            scene.pop_layer();
        }
    }
}

/// Keeps how opaque things are and gives them a single color, even emoji.
fn in_one_color(color: Color) -> FilterEffect {
    let [red, green, blue, alpha] = color.components;
    FilterEffect::ColorMatrix(ColorMatrix([
        0.0, 0.0, 0.0, 0.0, red, //
        0.0, 0.0, 0.0, 0.0, green, //
        0.0, 0.0, 0.0, 0.0, blue, //
        0.0, 0.0, 0.0, alpha, 0.0,
    ]))
}

/// Draws letters, over the lines under them and below those through them. `color`
/// replaces their own.
fn draw_text(
    runs: &Runs,
    visible: &Range<f64>,
    color: Option<Color>,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    draw_decorations(Place::Under, runs, visible, color, scene, transform);
    for run in runs {
        let color = color.unwrap_or(run.style().brush.color);
        draw_glyphs(run, color, scene, transform);
    }
    draw_decorations(Place::Through, runs, visible, color, scene, transform);
}

fn draw_decorations(
    place: Place,
    runs: &Runs,
    visible: &Range<f64>,
    replacement: Option<Color>,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    let has_line = |decoration: &Decoration| match place {
        Place::Under => decoration.underline,
        Place::Through => decoration.strikethrough,
    };
    let decorated = stretches(runs, |paint| paint.decoration.filter(has_line));
    // Lines are thicker and further away for larger text.
    let parts = decorated.flat_map(|(decoration, runs)| {
        runs.chunk_by(|a, b| a.run().font_size() == b.run().font_size())
            .map(move |runs| (decoration, runs))
    });
    for (Decoration { style, color, .. }, runs) in parts {
        let x = visible_extent(runs, visible);
        if x.is_empty() {
            continue;
        }
        // Emoji and other scripts can come from fonts that place lines elsewhere.
        let widest = runs
            .iter()
            .max_by(|a, b| a.advance().total_cmp(&b.advance()));
        let widest = widest.unwrap();
        let metrics = widest.run().font_metrics();
        let (offset, thickness) = match place {
            Place::Under => (metrics.underline_offset, metrics.underline_size),
            Place::Through => (metrics.strikethrough_offset, metrics.strikethrough_size),
        };
        let baseline = widest.baseline().into();
        decoration::Line::new(
            place,
            x,
            baseline,
            offset.into(),
            thickness.into(),
            transform,
        )
        .draw(style, replacement.unwrap_or(color), scene, transform);
    }
}

fn draw_glyphs(
    glyphs: &GlyphRun<Paint>,
    color: Color,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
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
        color,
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

/// The runs next to each other that have the same value, for those with one.
fn stretches<'a, 'b, T: PartialEq>(
    runs: &'b Runs<'a>,
    value: impl Fn(&Paint) -> Option<T> + Copy,
) -> impl Iterator<Item = (T, &'b Runs<'a>)> {
    let value = move |run: &GlyphRun<Paint>| value(&run.style().brush);
    runs.chunk_by(move |a, b| value(a) == value(b))
        .filter_map(move |runs| Some((value(&runs[0])?, runs)))
}

/// Where runs next to each other start and end.
fn extent(runs: &Runs) -> Range<f64> {
    let (Some(first), Some(last)) = (runs.first(), runs.last()) else {
        return 0.0..0.0;
    };
    first.offset().into()..(last.offset() + last.advance()).into()
}

fn visible_extent(runs: &Runs, visible: &Range<f64>) -> Range<f64> {
    let x = extent(runs);
    x.start.max(visible.start)..x.end.min(visible.end)
}

/// Moves the edges to the closest pixels, so that rectangles that touch have
/// nothing in between. Those that are turned stay as they are.
pub fn to_whole_pixels(rect: Rect, transform: Affine) -> Rect {
    let [scale_x, skew_y, skew_x, scale_y, ..] = transform.as_coeffs();
    if skew_x != 0.0 || skew_y != 0.0 || scale_x == 0.0 || scale_y == 0.0 {
        return rect;
    }
    let pixels = transform.transform_rect_bbox(rect);
    let rounded = Rect::new(
        pixels.x0.round(),
        pixels.y0.round(),
        pixels.x1.round(),
        pixels.y1.round(),
    );
    transform.inverse().transform_rect_bbox(rounded)
}
