use std::{ops::Range, slice, sync::Arc};

use anyrender::{
    AntiAliasing, Glyph, GlyphPixelSnap, PaintScene,
    filters::{Filter, FilterEffect, color_transformation::ColorMatrix},
};
use kurbo::{Affine, Point, Rect, Size, Vec2};
use parley::{GlyphRun, Layout, PositionedLayoutItem, Run};
use peniko::{BlendMode, Color, Fill};

use crate::{
    Block, Breaks, Paint, Shadow, TextLayout,
    decoration::{self, Place},
};

/// What's drawn before the rest, so that a line never covers another one's text.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Backgrounds,
    Shadows,
    Text,
}

/// What's selected. It's behind the text, but over its backgrounds.
#[derive(Debug, Clone, PartialEq)]
pub struct Highlight {
    pub areas: Vec<Rect>,
    pub color: Color,
}

impl TextLayout {
    /// What it can cover. Letters can reach out of their line, but not by a whole
    /// line.
    pub fn bounds(&self) -> Rect {
        let size = Size::new(self.width.into(), self.height.into());
        let text = Rect::from_origin_size((0.0, f64::from(self.top)), size);
        let letters = text.inflate(size.height, size.height);
        self.paints()
            .filter_map(|paint| paint.shadow)
            .fold(letters, |bounds, shadow| {
                bounds.union(Filter::region_for_bounds(letters, &[shadow.blur()]) + shadow.offset)
            })
    }

    pub fn draw(
        &self,
        scene: &mut impl PaintScene,
        transform: Affine,
        highlight: Option<&Highlight>,
    ) {
        if self.paints().any(|paint| paint.background.is_some()) {
            self.draw_layer(Layer::Backgrounds, scene, transform);
        }
        if let Some(Highlight { areas, color }) = highlight {
            for area in areas {
                fill(*area, *color, scene, transform);
            }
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
        for Block {
            layout, breaks, y, ..
        } in &self.blocks
        {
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
                    Layer::Text => draw_text(&line.items, &line.visible, None, scene, transform),
                }
            }
            if is_clipped {
                scene.pop_layer();
            }
        }
    }
}

impl TextLayout {
    /// The run whose letters are at a point, if any. An ellipsis is a part of the run
    /// next to it.
    pub fn run_at(&self, point: Point) -> Option<usize> {
        let mut blocks = self.blocks.iter().rev();
        let block = blocks.find(|block| point.y >= block.y.into())?;
        let y = point.y - f64::from(block.y);
        let line = lines(&block.layout).find(|line| (line.top..line.bottom).contains(&y))?;
        let item = line.items.iter().find(|item| {
            let x = visible_extent(slice::from_ref(item), &line.visible);
            item.glyphs.is_some() && x.contains(&point.x)
        })?;
        Some(item.paint.run)
    }

    /// What some runs cover together, if they weren't cut.
    pub fn runs_area(&self, runs: &[usize]) -> Option<Rect> {
        let mut areas = self.blocks.iter().flat_map(|block| {
            lines(&block.layout).filter_map(|line| {
                let items = line.items.iter();
                let areas = items
                    .filter(|item| runs.contains(&item.paint.run))
                    .map(|item| visible_extent(slice::from_ref(item), &line.visible))
                    .filter(|x| x.start < x.end)
                    .map(|x| Rect::new(x.start, line.top, x.end, line.bottom));
                let y = f64::from(block.y);
                Some(areas.reduce(|a, b| a.union(b))? + Vec2::new(0.0, y))
            })
        });
        let first = areas.next()?;
        Some(areas.fold(first, |a, b| a.union(b)))
    }

    pub fn lines(&self) -> Vec<LineInfo<'_>> {
        let mut infos = Vec::with_capacity(self.line_count());
        let mut starts = Vec::with_capacity(self.line_count());
        for block in &self.blocks {
            for (line, info) in block.layout.lines().zip(lines(&block.layout)) {
                let baseline = f64::from(line.metrics().baseline);
                let fonts = info.items.iter().filter_map(|item| item.glyphs.as_ref());
                let fonts = fonts.map(|glyphs| glyphs.run().font_metrics());
                let (cap_height, x_height) = fonts.fold((0.0, 0.0), |(cap, x), font| {
                    (
                        font.cap_height.unwrap_or(font.ascent).max(cap),
                        font.x_height.unwrap_or(font.ascent / 2.0).max(x),
                    )
                });
                let y = f64::from(block.y);
                let x = info.visible;
                starts.push(block.start + line.text_range().start);
                infos.push(LineInfo {
                    text: "",
                    frame: Rect::new(x.start, y + info.top, x.end, y + info.bottom),
                    ascender: baseline - info.top,
                    descender: info.bottom - baseline,
                    cap_height: cap_height.into(),
                    x_height: x_height.into(),
                });
            }
        }
        starts.push(self.text.len());
        for (info, range) in infos.iter_mut().zip(starts.windows(2)) {
            info.text = &self.text[range[0]..range[1]];
        }
        infos
    }

    /// The runs that are views, and where they are. Those that were cut aren't
    /// there.
    pub fn views(&self) -> impl Iterator<Item = (usize, Rect)> {
        self.blocks.iter().flat_map(|block| {
            let items = block.layout.lines().flat_map(|line| line.items());
            items.filter_map(|item| match item {
                PositionedLayoutItem::GlyphRun(_) => None,
                PositionedLayoutItem::InlineBox(view) => {
                    let origin = Point::new(view.x.into(), (block.y + view.y).into());
                    let size = Size::new(view.width.into(), view.height.into());
                    Some((view.id as usize, Rect::from_origin_size(origin, size)))
                }
            })
        })
    }
}

impl Shadow {
    fn blur(&self) -> FilterEffect {
        // The same as a box's.
        FilterEffect::blur(self.radius / 2.0)
    }
}

/// A line as it's shown. Lengths are in logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct LineInfo<'a> {
    /// With the line break or space that it ends with.
    pub text: &'a str,
    /// Without the blank space that wrapping leaves at its end.
    pub frame: Rect,
    /// How far the line reaches over and under the letters' baseline.
    pub ascender: f64,
    pub descender: f64,
    /// How tall capital letters and an "x" are, in the largest font.
    pub cap_height: f64,
    pub x_height: f64,
}

struct Line<'a> {
    /// From left to right.
    items: Vec<Item<'a>>,
    /// Where the text is, without the blank space that wrapping leaves at its end.
    visible: Range<f64>,
    top: f64,
    bottom: f64,
}

/// Some letters with a single style, or a view.
struct Item<'a> {
    x: Range<f64>,
    paint: &'a Paint,
    /// None for a view.
    glyphs: Option<GlyphRun<'a, Paint>>,
}

fn lines(layout: &Layout<Paint>) -> impl Iterator<Item = Line<'_>> {
    layout.lines().map(|line| {
        let items: Vec<_> = line
            .items()
            .filter_map(|item| match item {
                PositionedLayoutItem::GlyphRun(glyphs) => Some(Item {
                    x: glyphs.offset().into()..(glyphs.offset() + glyphs.advance()).into(),
                    paint: &glyphs.style().brush,
                    glyphs: Some(glyphs),
                }),
                PositionedLayoutItem::InlineBox(view) => {
                    let mut paints = layout.styles().iter().map(|style| &style.brush);
                    Some(Item {
                        x: view.x.into()..(view.x + view.width).into(),
                        paint: paints.find(|paint| paint.run as u64 == view.id)?,
                        glyphs: None,
                    })
                }
            })
            .collect();
        let metrics = line.metrics();
        let hanging = f64::from(metrics.hanging_advance);
        let mut visible = extent(&items);
        if layout.is_rtl() {
            visible.start += hanging;
        } else {
            visible.end -= hanging;
        }
        Line {
            items,
            visible,
            top: metrics.block_min_coord.into(),
            bottom: metrics.block_max_coord.into(),
        }
    })
}

impl Line<'_> {
    fn draw_backgrounds(&self, scene: &mut impl PaintScene, transform: Affine) {
        for (color, items) in stretches(&self.items, |item| item.paint.background) {
            let x = visible_extent(items, &self.visible);
            if x.is_empty() {
                continue;
            }
            let area = Rect::new(x.start, self.top, x.end, self.bottom);
            fill(area, color, scene, transform);
        }
    }

    fn draw_shadows(&self, scene: &mut impl PaintScene, transform: Affine) {
        for (shadow, items) in stretches(&self.items, |item| {
            item.glyphs.as_ref().and(item.paint.shadow)
        }) {
            let x = extent(items);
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
            draw_text(items, &self.visible, Some(Color::BLACK), scene, transform);
            scene.pop_layer();
        }
    }
}

fn fill(area: Rect, color: Color, scene: &mut impl PaintScene, transform: Affine) {
    scene.fill(
        Fill::NonZero,
        transform,
        color,
        None,
        &to_whole_pixels(area, transform),
        AntiAliasing::Enabled,
    );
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
    items: &[Item],
    visible: &Range<f64>,
    color: Option<Color>,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    draw_decorations(Place::Under, items, visible, color, scene, transform);
    for item in items {
        if let Some(glyphs) = &item.glyphs {
            draw_glyphs(glyphs, color.unwrap_or(item.paint.color), scene, transform);
        }
    }
    draw_decorations(Place::Through, items, visible, color, scene, transform);
}

fn draw_decorations(
    place: Place,
    items: &[Item],
    visible: &Range<f64>,
    replacement: Option<Color>,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    // Lines are thicker and further away for larger text, and views have none.
    let decorated = stretches(items, |item| {
        let decoration = item.paint.decoration.filter(|decoration| match place {
            Place::Under => decoration.underline,
            Place::Through => decoration.strikethrough,
        })?;
        Some((decoration, item.glyphs.as_ref()?.run().font_size()))
    });
    for ((decoration, _), items) in decorated {
        let x = visible_extent(items, visible);
        if x.is_empty() {
            continue;
        }
        // Emoji and other scripts can come from fonts that place lines elsewhere.
        let glyphs = items.iter().filter_map(|item| item.glyphs.as_ref());
        let widest = glyphs.max_by(|a, b| a.advance().total_cmp(&b.advance()));
        let widest = widest.unwrap();
        let metrics = widest.run().font_metrics();
        let (offset, thickness) = match place {
            Place::Under => (metrics.underline_offset, metrics.underline_size),
            Place::Through => (metrics.strikethrough_offset, metrics.strikethrough_size),
        };
        let baseline = widest.baseline().into();
        let color = replacement.unwrap_or(decoration.color);
        decoration::Line::new(
            place,
            x,
            baseline,
            offset.into(),
            thickness.into(),
            transform,
        )
        .draw(decoration.style, color, scene, transform);
    }
}

fn draw_glyphs(
    glyphs: &GlyphRun<Paint>,
    color: Color,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    let run = glyphs.run();
    let (embolden, skew) = synthesis(run);
    scene.draw_glyphs(
        run.font(),
        run.font_size(),
        GlyphPixelSnap::Baseline,
        bytemuck::cast_slice(run.normalized_coords()),
        Vec2::new(embolden, embolden),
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

/// How to make letters bold and italic, for fonts without those of their own.
pub fn synthesis(run: &Run<Paint>) -> (f64, Option<Affine>) {
    let synthesis = run.synthesis();
    let embolden = if synthesis.embolden() {
        f64::from(run.font_size()) / 48.0
    } else {
        0.0
    };
    let skew = synthesis
        .skew()
        .map(|degrees| Affine::skew(-f64::from(degrees).to_radians().tan(), 0.0));
    (embolden, skew)
}

/// The items next to each other that have the same value, for those with one.
fn stretches<'a, 'b, T: PartialEq>(
    items: &'b [Item<'a>],
    value: impl Fn(&Item) -> Option<T> + Copy,
) -> impl Iterator<Item = (T, &'b [Item<'a>])> {
    items
        .chunk_by(move |a, b| value(a) == value(b))
        .filter_map(move |items| Some((value(&items[0])?, items)))
}

/// Where items next to each other start and end.
fn extent(items: &[Item]) -> Range<f64> {
    match items {
        [] => 0.0..0.0,
        [first, ..] => first.x.start..items[items.len() - 1].x.end,
    }
}

fn visible_extent(items: &[Item], visible: &Range<f64>) -> Range<f64> {
    let x = extent(items);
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
