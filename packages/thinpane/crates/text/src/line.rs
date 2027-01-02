//! Text in a single line, for those who place its letters themselves.

use std::ops::Range;

use anyrender::{AntiAliasing, Glyph, GlyphPixelSnap, PaintScene};
use kurbo::{Affine, BezPath, PathEl, Shape as _, Stroke, StrokeOpts, Vec2};
use parley::{BaseDirection, Layout, LineBreak, PositionedLayoutItem, Run};
use peniko::{Color, Fill, FontData};
use skrifa::{
    FontRef, GlyphId, MetadataProvider, Tag,
    instance::Size,
    outline::{DrawSettings, OutlinePen},
};

use crate::{Breaks, Paint, Piece, Style, TextContext, break_lines, draw::synthesis};

/// A line, however long its text is.
#[derive(Debug, Clone, Default)]
pub struct Line {
    /// From left to right.
    pub clusters: Vec<Cluster>,
    pub metrics: Metrics,
}

/// How far things are from the baseline, in logical pixels. All of them are above it but the
/// descender.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Metrics {
    pub ascender: f64,
    pub descender: f64,
    /// How tall an "x" is.
    pub x_height: f64,
    pub underline: Bar,
    pub strikethrough: Bar,
}

/// A line under letters or through them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bar {
    /// Where its top is.
    pub top: f64,
    pub thickness: f64,
}

/// Letters that belong together, like one with its accents. A ligature is all in the first
/// of its clusters.
#[derive(Debug, Clone)]
pub struct Cluster {
    /// Where it is in the text.
    pub range: Range<usize>,
    /// How much space it takes.
    pub advance: f64,
    /// What it looks like, relative to where it starts on the baseline.
    pub outline: BezPath,
    /// For emoji and others that have their own colors, and no outline.
    pub picture: Option<Picture>,
}

/// Letters that have their own colors.
#[derive(Debug, Clone)]
pub struct Picture {
    font: FontData,
    size: f32,
    coords: Box<[i16]>,
    glyphs: Vec<Glyph>,
}

impl Picture {
    pub fn draw(&self, scene: &mut impl PaintScene, opacity: f32, transform: Affine) {
        scene.draw_glyphs(
            &self.font,
            self.size,
            GlyphPixelSnap::None,
            &self.coords,
            Vec2::ZERO,
            Fill::NonZero,
            Color::BLACK,
            opacity,
            transform,
            None,
            self.glyphs.iter().copied(),
            AntiAliasing::Enabled,
        );
    }
}

/// Letters of one font, next to each other, for `draw_glyphs`.
#[derive(Debug, Clone)]
pub struct Glyphs {
    pub font: FontData,
    pub size: f32,
    pub coords: Box<[i16]>,
    /// For fonts without a bold or an italic of their own.
    pub embolden: Vec2,
    pub skew: Option<Affine>,
    /// From where the text starts on the baseline.
    pub glyphs: Vec<Glyph>,
    /// How much space they take.
    pub advance: f64,
}

impl TextContext {
    /// The letters of a text in a single line. Only the style's font matters.
    pub fn glyphs(&mut self, text: &str, style: &Style) -> Vec<Glyphs> {
        let layout = self.shape_line(text, style);
        let mut found = Vec::new();
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyphs) = item else {
                    continue;
                };
                let run = glyphs.run();
                let (embolden, skew) = synthesis(run);
                let baseline = glyphs.baseline();
                found.push(Glyphs {
                    font: run.font().clone(),
                    size: run.font_size(),
                    coords: bytemuck::cast_slice(run.normalized_coords()).into(),
                    embolden: Vec2::new(embolden, embolden),
                    skew,
                    glyphs: glyphs
                        .positioned_glyphs()
                        .map(|glyph| Glyph {
                            id: glyph.id,
                            x: glyph.x,
                            y: glyph.y - baseline,
                        })
                        .collect(),
                    advance: glyphs.advance().into(),
                });
            }
        }
        found
    }

    /// Lays out text in a single line. Only the style's font matters.
    pub fn line(&mut self, text: &str, style: &Style) -> Line {
        let layout = self.shape_line(text, style);
        let mut line = Line::default();
        for run in layout.lines().flat_map(|line| line.runs()) {
            line.add(&run);
        }
        line
    }

    fn shape_line(&mut self, text: &str, style: &Style) -> Layout<Paint> {
        let piece = Piece {
            text,
            style,
            view: None,
            run: 0,
        };
        let mut layout = self.shape(&[piece], text, BaseDirection::Auto, LineBreak::default());
        break_lines(&mut layout, Breaks::Never, f32::INFINITY);
        layout
    }
}

impl Line {
    fn add(&mut self, run: &Run<Paint>) {
        let metrics = run.font_metrics();
        // The first is the one that was asked for, if that has the letters.
        if self.clusters.is_empty() {
            self.metrics = Metrics {
                ascender: metrics.ascent.into(),
                descender: metrics.descent.into(),
                x_height: metrics.x_height.unwrap_or(metrics.ascent / 2.0).into(),
                underline: Bar {
                    top: metrics.underline_offset.into(),
                    thickness: metrics.underline_size.into(),
                },
                strikethrough: Bar {
                    top: metrics.strikethrough_offset.into(),
                    thickness: metrics.strikethrough_size.into(),
                },
            };
        }
        let letters = Letters::new(run);
        for cluster in run.visual_clusters() {
            let mut x = 0.0;
            let glyphs = cluster.glyphs().map(|glyph| {
                let placed = Glyph {
                    id: glyph.id,
                    x: x + glyph.x,
                    y: glyph.y,
                };
                x += glyph.advance;
                placed
            });
            let glyphs: Vec<_> = glyphs.collect();
            let mut outline = BezPath::new();
            let mut picture = None;
            if let Some(letters) = &letters {
                if glyphs.iter().any(|glyph| letters.has_colors(glyph.id)) {
                    picture = Some(Picture {
                        font: run.font().clone(),
                        size: run.font_size(),
                        coords: letters.coords.into(),
                        glyphs,
                    });
                } else {
                    for glyph in glyphs {
                        let place = Affine::translate((glyph.x.into(), glyph.y.into()));
                        outline.extend(place * letters.outline(glyph.id));
                    }
                }
            }
            self.clusters.push(Cluster {
                range: cluster.text_range(),
                advance: cluster.advance().into(),
                outline,
                picture,
            });
        }
    }
}

/// Those of a font at a size.
struct Letters<'a> {
    font: FontRef<'a>,
    size: Size,
    coords: &'a [i16],
    has_colors: bool,
    /// For fonts without a bold or an italic of their own.
    embolden: f64,
    skew: Option<Affine>,
}

impl<'a> Letters<'a> {
    fn new(run: &Run<'a, Paint>) -> Option<Self> {
        let data = run.font();
        let font = FontRef::from_index(data.data.data(), data.index).ok()?;
        let has_table = |name| font.table_data(Tag::new(name)).is_some();
        let (embolden, skew) = synthesis(run);
        Some(Self {
            has_colors: [b"COLR", b"CBDT", b"sbix", b"SVG "]
                .into_iter()
                .any(has_table),
            font,
            size: Size::new(run.font_size()),
            coords: bytemuck::cast_slice(run.normalized_coords()),
            embolden,
            skew,
        })
    }

    fn has_colors(&self, glyph: u32) -> bool {
        let glyph = GlyphId::new(glyph);
        self.has_colors
            && (self.font.color_glyphs().get(glyph).is_some()
                || self
                    .font
                    .bitmap_strikes()
                    .glyph_for_size(self.size, glyph)
                    .is_some())
    }

    fn outline(&self, glyph: u32) -> BezPath {
        let mut pen = Pen(BezPath::new());
        if let Some(outline) = self.font.outline_glyphs().get(GlyphId::new(glyph)) {
            let coords: Vec<_> = self
                .coords
                .iter()
                .map(|coord| skrifa::instance::NormalizedCoord::from_bits(*coord))
                .collect();
            // Without one, it's a font that's broken.
            let _ = outline.draw(DrawSettings::unhinted(self.size, &coords[..]), &mut pen);
        }
        let mut outline = pen.0;
        if self.embolden > 0.0 {
            outline = embolden(&outline, self.embolden);
        }
        if let Some(skew) = self.skew {
            outline.apply_affine(skew);
        }
        outline
    }
}

/// Moves the edges of a glyph outwards.
fn embolden(outline: &BezPath, amount: f64) -> BezPath {
    let is_clockwise = outline.area() > 0.0;
    let mut bold = outline.clone();
    for contour in outline.subpaths() {
        let contour = BezPath::from_vec(contour.to_vec());
        let edge = kurbo::stroke(&contour, &Stroke::new(amount), &StrokeOpts::default(), 0.01);
        // Those of holes would take away from the letter.
        if (edge.area() > 0.0) == is_clockwise {
            bold.extend(edge);
        } else {
            bold.extend(edge.reverse_subpaths());
        }
    }
    bold
}

/// Fonts have y upwards.
struct Pen(BezPath);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(PathEl::MoveTo(flip(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(PathEl::LineTo(flip(x, y)));
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.push(PathEl::QuadTo(flip(cx, cy), flip(x, y)));
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0
            .push(PathEl::CurveTo(flip(ax, ay), flip(bx, by), flip(x, y)));
    }

    fn close(&mut self) {
        self.0.push(PathEl::ClosePath);
    }
}

fn flip(x: f32, y: f32) -> kurbo::Point {
    (f64::from(x), -f64::from(y)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_outlines() {
        let line = TextContext::default().line("i o", &Style::default());
        let [i, space, o] = &line.clusters[..] else {
            panic!("{line:?}");
        };
        assert_eq!(
            (&i.range, &space.range, &o.range),
            (&(0..1), &(1..2), &(2..3))
        );
        assert!(space.outline.is_empty() && space.advance > 0.0);
        let bounds = o.outline.bounding_box();
        // It stands on the baseline.
        assert!((bounds.y1).abs() < 1.0 && bounds.y0 < -line.metrics.x_height + 1.0);
        assert!(bounds.x0 > 0.0 && bounds.x1 < o.advance);
        assert!(i.advance < o.advance);
    }

    #[test]
    fn has_pictures() {
        let line = TextContext::default().line("👋a", &Style::default());
        let kinds = line
            .clusters
            .iter()
            .map(|cluster| (cluster.picture.is_some(), cluster.outline.is_empty()));
        assert_eq!(kinds.collect::<Vec<_>>(), [(true, true), (false, false)]);
    }

    #[test]
    fn has_glyphs_by_font() {
        let runs = TextContext::default().glyphs("ab👋", &Style::default());
        let [letters, emoji] = &runs[..] else {
            panic!("{runs:?}");
        };
        let [a, b] = &letters.glyphs[..] else {
            panic!("{letters:?}");
        };
        assert_eq!((a.x, a.y, b.y), (0.0, 0.0, 0.0));
        assert!(b.x > 0.0 && letters.advance > f64::from(b.x));
        assert_eq!(emoji.glyphs.len(), 1);
        assert_ne!(letters.font.data.id(), emoji.font.data.id());
    }

    #[test]
    fn makes_letters_bold() {
        // A ring, whose hole goes the other way.
        let ring = BezPath::from_svg("M0 0h10v10h-10zM3 3v4h4v-4z").unwrap();
        let bold = embolden(&ring, 2.0);
        let winds = |x, y| bold.winding((x, y).into()) != 0;
        assert!(winds(-0.5, 5.0) && winds(1.5, 5.0) && winds(2.5, 5.0) && winds(3.5, 5.0));
        assert!(!winds(5.0, 5.0) && !winds(-1.5, 5.0));
    }
}
