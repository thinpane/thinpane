//! How shapes are painted, which they often have from the elements around them.

use components::{
    kurbo::{Cap, Join, Size, Stroke},
    peniko::{Color, Fill},
};

use crate::{
    attributes::{Attributes, Brush},
    length::{Length, Reference},
};

#[derive(Clone)]
pub struct Style<'a> {
    pub color: Color,
    fill: Option<Brush>,
    fill_opacity: f32,
    pub fill_rule: Fill,
    stroke: Option<Brush>,
    stroke_opacity: f32,
    stroke_width: Length,
    cap: Cap,
    join: Join,
    miter_limit: f64,
    dashes: &'a [Length],
    dash_offset: f64,
}

impl Default for Style<'_> {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            fill: Some(Brush::Color(Color::BLACK)),
            fill_opacity: 1.0,
            fill_rule: Fill::NonZero,
            stroke: None,
            stroke_opacity: 1.0,
            stroke_width: Length::Absolute(1.0),
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
            dashes: &[],
            dash_offset: 0.0,
        }
    }
}

impl<'a> Style<'a> {
    /// That of an element inside of one with this.
    pub fn inside(&self, own: &'a Attributes) -> Self {
        Self {
            color: own.color.unwrap_or(self.color),
            fill: own.fill.unwrap_or(self.fill),
            fill_opacity: own.fill_opacity.unwrap_or(self.fill_opacity),
            fill_rule: own.fill_rule.unwrap_or(self.fill_rule),
            stroke: own.stroke.unwrap_or(self.stroke),
            stroke_opacity: own.stroke_opacity.unwrap_or(self.stroke_opacity),
            stroke_width: own.stroke_width.unwrap_or(self.stroke_width),
            cap: own.cap.unwrap_or(self.cap),
            join: own.join.unwrap_or(self.join),
            miter_limit: own.miter_limit.unwrap_or(self.miter_limit),
            dashes: own.dashes.as_deref().unwrap_or(self.dashes),
            dash_offset: own.dash_offset.unwrap_or(self.dash_offset),
        }
    }

    /// None if shapes aren't filled.
    pub fn fill(&self) -> Option<Color> {
        self.paint(self.fill?, self.fill_opacity)
    }

    /// None if they have no stroke.
    pub fn stroke(&self) -> Option<Color> {
        self.paint(self.stroke?, self.stroke_opacity)
    }

    fn paint(&self, brush: Brush, opacity: f32) -> Option<Color> {
        let color = match brush {
            Brush::Color(color) => color,
            Brush::CurrentColor => self.color,
        };
        let color = color.multiply_alpha(opacity);
        (color.components[3] > 0.0).then_some(color)
    }

    /// The stroke's line, whatever it's painted with.
    pub fn line(&self, viewport: Size) -> Stroke {
        let resolve = |length: Length| length.resolve(viewport, Reference::Diagonal);
        let line = Stroke::new(resolve(self.stroke_width))
            .with_caps(self.cap)
            .with_join(self.join)
            .with_miter_limit(self.miter_limit);
        let dashes = || self.dashes.iter().map(|length| resolve(*length));
        // Then it's a line like any other.
        if dashes().any(|dash| dash < 0.0) || dashes().sum::<f64>() <= 0.0 {
            return line;
        }
        line.with_dashes(self.dash_offset, dashes())
    }
}
