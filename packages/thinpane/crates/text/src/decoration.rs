//! Draws lines under and through text.

use std::ops::Range;

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, BezPath, Cap, Circle, Rect, Shape, Stroke};
use peniko::{Color, Fill};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoration {
    pub underline: bool,
    pub strikethrough: bool,
    pub style: LineStyle,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineStyle {
    #[default]
    Solid,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Under,
    Through,
}

/// A line along some text.
pub struct Line {
    pub place: Place,
    pub x: Range<f64>,
    pub top: f64,
    pub thickness: f64,
}

impl Line {
    /// Places a line on whole physical pixels, like letters are. `offset` is how
    /// far above the text's baseline it is.
    pub fn new(
        place: Place,
        x: Range<f64>,
        baseline: f64,
        offset: f64,
        thickness: f64,
        transform: Affine,
    ) -> Self {
        let [_, skew_y, skew_x, scale, _, y] = transform.as_coeffs();
        let (top, thickness) = if skew_x == 0.0 && skew_y == 0.0 && scale > 0.0 {
            let baseline = (baseline * scale + y).round();
            let top = baseline - (offset * scale).round();
            let thickness = (thickness * scale).round().max(1.0);
            ((top - y) / scale, thickness / scale)
        } else {
            (baseline - offset, thickness)
        };
        Self {
            place,
            x,
            top,
            thickness,
        }
    }

    pub fn draw(
        &self,
        style: LineStyle,
        color: Color,
        scene: &mut impl PaintScene,
        transform: Affine,
    ) {
        let Self {
            ref x,
            top,
            thickness,
            place,
        } = *self;
        let mut fill = |shape: &BezPath| {
            scene.fill(
                Fill::NonZero,
                transform,
                color,
                None,
                shape,
                AntiAliasing::Enabled,
            );
        };
        let rect = |x: Range<f64>, top| Rect::new(x.start, top, x.end, top + thickness);
        match style {
            LineStyle::Solid => fill(&rect(x.clone(), top).to_path(TOLERANCE)),
            LineStyle::Double => {
                // The gap is as thick as the lines, and in the middle of text.
                let first = match place {
                    Place::Under => top,
                    Place::Through => top - thickness,
                };
                let mut lines = rect(x.clone(), first).to_path(TOLERANCE);
                let second = rect(x.clone(), first + 2.0 * thickness);
                lines.extend(second.path_elements(TOLERANCE));
                fill(&lines);
            }
            LineStyle::Dotted => {
                fill(&self.repeat(1.0, 1.0, |dot| {
                    let center = (dot.start + thickness / 2.0, top + thickness / 2.0);
                    Circle::new(center, thickness / 2.0).to_path(TOLERANCE)
                }));
            }
            LineStyle::Dashed => {
                fill(&self.repeat(3.0, 2.0, |dash| rect(dash, top).to_path(TOLERANCE)));
            }
            LineStyle::Wavy => scene.stroke(
                &Stroke::new(thickness).with_caps(Cap::Butt),
                transform,
                color,
                None,
                &self.wave(),
                AntiAliasing::Enabled,
            ),
        }
    }

    /// Repeats a shape so that the line starts and ends with one. The shapes and
    /// the gaps between them are given in thicknesses, and change a bit to fit.
    fn repeat(&self, length: f64, gap: f64, shape: impl Fn(Range<f64>) -> BezPath) -> BezPath {
        let step = length + gap;
        let whole = self.x.end - self.x.start;
        let count = ((whole / self.thickness + gap) / step).round().max(1.0);
        let unit = whole / (count * step - gap);
        let mut path = BezPath::new();
        for index in 0..count as usize {
            let start = self.x.start + index as f64 * step * unit;
            path.extend(shape(start..start + length * unit));
        }
        path
    }

    fn wave(&self) -> BezPath {
        let whole = self.x.end - self.x.start;
        let count = (whole / (3.0 * self.thickness)).round().max(1.0);
        let step = whole / count;
        // Curves reach half as far as the points that pull them.
        let pull = 2.5 * self.thickness;
        let middle = self.top + self.thickness / 2.0;
        let middle = match self.place {
            Place::Under => middle + pull / 2.0,
            Place::Through => middle,
        };
        let mut wave = BezPath::new();
        wave.move_to((self.x.start, middle));
        for index in 0..count as usize {
            let start = self.x.start + index as f64 * step;
            let pull = if index % 2 == 0 { -pull } else { pull };
            wave.quad_to((start + step / 2.0, middle + pull), (start + step, middle));
        }
        wave
    }
}

const TOLERANCE: f64 = 0.01;
