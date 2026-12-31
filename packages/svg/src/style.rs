//! How shapes are painted, which they often have from the elements around them.

use thinpane_native::{
    kurbo::{Cap, Join, Size, Stroke},
    peniko::{Color, Fill},
};

use crate::{
    Kind, Node,
    attributes::{Attributes, Brush},
    font::Font,
    length::{Length, Reference},
};

#[derive(Clone)]
pub struct Style<'a> {
    pub color: Color,
    fill: Option<&'a Brush>,
    fill_opacity: f32,
    fill_rule: Fill,
    /// Only for shapes in a clip path.
    clip_rule: Fill,
    /// If only their form matters.
    is_silhouette: bool,
    stroke: Option<&'a Brush>,
    stroke_opacity: f32,
    stroke_width: Length,
    cap: Cap,
    join: Join,
    miter_limit: f64,
    dashes: &'a [Length],
    dash_offset: f64,
    pub markers: Markers<'a>,
    context_fill: Option<&'a Brush>,
    context_stroke: Option<&'a Brush>,
    pub font: Font<'a>,
    /// Whether it's for what's inside of a text.
    pub is_in_text: bool,
}

/// What's at the corners of lines, by name.
#[derive(Clone, Copy, Default)]
pub struct Markers<'a> {
    pub start: Option<&'a str>,
    pub mid: Option<&'a str>,
    pub end: Option<&'a str>,
}

const BLACK: &Brush = &Brush::Color(Color::BLACK);

impl Default for Style<'_> {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            fill: Some(BLACK),
            fill_opacity: 1.0,
            fill_rule: Fill::NonZero,
            clip_rule: Fill::NonZero,
            is_silhouette: false,
            stroke: None,
            stroke_opacity: 1.0,
            stroke_width: Length::Absolute(1.0),
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
            dashes: &[],
            dash_offset: 0.0,
            markers: Markers::default(),
            context_fill: None,
            context_stroke: None,
            font: Font::default(),
            is_in_text: false,
        }
    }
}

impl<'a> Style<'a> {
    /// That of an element inside of one with this.
    pub fn inside(&self, own: &'a Attributes) -> Self {
        let brush = |own: &'a Option<Option<Brush>>, inherited| match own {
            None => inherited,
            Some(Some(Brush::ContextFill)) => self.context_fill,
            Some(Some(Brush::ContextStroke)) => self.context_stroke,
            Some(brush) => brush.as_ref(),
        };
        let marker = |own: &'a Option<Box<str>>, inherited| own.as_deref().or(inherited);
        Self {
            color: own.color.unwrap_or(self.color),
            fill: brush(&own.fill, self.fill),
            fill_opacity: own.fill_opacity.unwrap_or(self.fill_opacity),
            fill_rule: own.fill_rule.unwrap_or(self.fill_rule),
            clip_rule: own.clip_rule.unwrap_or(self.clip_rule),
            stroke: brush(&own.stroke, self.stroke),
            stroke_opacity: own.stroke_opacity.unwrap_or(self.stroke_opacity),
            stroke_width: own.stroke_width.unwrap_or(self.stroke_width),
            cap: own.cap.unwrap_or(self.cap),
            join: own.join.unwrap_or(self.join),
            miter_limit: own.miter_limit.unwrap_or(self.miter_limit),
            dashes: own.dashes.as_deref().unwrap_or(self.dashes),
            dash_offset: own.dash_offset.unwrap_or(self.dash_offset),
            markers: Markers {
                start: marker(&own.marker_start, self.markers.start),
                mid: marker(&own.marker_mid, self.markers.mid),
                end: marker(&own.marker_end, self.markers.end),
            },
            font: own
                .font
                .as_ref()
                .map_or_else(|| self.font.clone(), |font| self.font.inside(font)),
            ..*self
        }
    }

    /// For what's in an element with this.
    pub fn for_contents(&self, node: &Node) -> Self {
        match node.kind {
            Kind::Use(_) => self.clone().with_context(self),
            Kind::Text(_) => Self {
                is_in_text: true,
                ..self.clone()
            },
            _ => self.clone(),
        }
    }

    /// For all that's in a clip path of an element with this.
    pub fn silhouette(&self) -> Self {
        Self {
            clip_rule: self.clip_rule,
            is_silhouette: true,
            font: self.font.clone(),
            ..Self::default()
        }
    }

    pub fn is_silhouette(&self) -> bool {
        self.is_silhouette
    }

    /// What's inside can be painted like an element with that one.
    pub fn with_context(self, style: &Self) -> Self {
        Self {
            context_fill: style.fill,
            context_stroke: style.stroke,
            ..self
        }
    }

    /// With how much of it's there. None if shapes aren't filled.
    pub fn fill(&self) -> Option<(&'a Brush, f32)> {
        if self.is_silhouette {
            return Some((BLACK, 1.0));
        }
        Some((self.fill?, self.fill_opacity))
    }

    pub fn fill_rule(&self) -> Fill {
        if self.is_silhouette {
            self.clip_rule
        } else {
            self.fill_rule
        }
    }

    /// The same for the stroke.
    pub fn stroke(&self) -> Option<(&'a Brush, f32)> {
        if self.is_silhouette {
            return None;
        }
        Some((self.stroke?, self.stroke_opacity))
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
