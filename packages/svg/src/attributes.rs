//! What every element can have.

use serde::{Deserialize, Deserializer};
use thinpane_native::{
    kurbo::{Affine, Cap, Join},
    peniko::{Color, Fill},
};

use crate::{
    find::Touchable,
    font::{FontAttributes, read_font},
    length::Length,
};

/// Those that aren't there come from the elements around.
#[derive(Deserialize)]
#[serde(from = "Properties")]
pub struct Attributes {
    /// What others refer to it with.
    pub name: Option<Box<str>>,
    pub is_hidden: bool,
    pub transform: Affine,
    pub opacity: f32,
    pub color: Option<Color>,
    /// Inside is none if nothing is painted.
    pub fill: Option<Option<Brush>>,
    pub fill_opacity: Option<f32>,
    pub fill_rule: Option<Fill>,
    pub stroke: Option<Option<Brush>>,
    pub stroke_opacity: Option<f32>,
    pub stroke_width: Option<Length>,
    pub cap: Option<Cap>,
    pub join: Option<Join>,
    pub miter_limit: Option<f64>,
    /// Boxed, as few have them.
    pub dashes: Option<Box<[Length]>>,
    pub dash_offset: Option<f64>,
    pub keeps_stroke_width: bool,
    pub clip_path: Option<Box<str>>,
    pub clip_rule: Option<Fill>,
    pub mask: Option<Box<str>>,
    pub marker_start: Option<Box<str>>,
    pub marker_mid: Option<Box<str>>,
    pub marker_end: Option<Box<str>>,
    /// Boxed, as few have it.
    pub font: Option<Box<FontAttributes>>,
    pub touchable: Touchable,
}

#[derive(Debug, PartialEq)]
pub enum Brush {
    Color(Color),
    CurrentColor,
    /// A gradient or a pattern, by its name.
    Reference(Box<str>),
    /// Those of what a marker is on, or of what uses an element.
    ContextFill,
    ContextStroke,
}

/// As they're in JavaScript, with numbers for most of what can only be a few things.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Properties {
    /// Names those that the element sets itself, as others have a default instead.
    #[serde(default)]
    prop_list: Vec<String>,
    name: Option<Box<str>>,
    display: Option<String>,
    matrix: Option<[f64; 6]>,
    opacity: Option<f32>,
    color: Option<Rgba>,
    fill: Option<RawBrush>,
    fill_opacity: Option<f32>,
    fill_rule: Option<u8>,
    stroke: Option<RawBrush>,
    stroke_opacity: Option<f32>,
    stroke_width: Option<Length>,
    stroke_linecap: Option<u8>,
    stroke_linejoin: Option<u8>,
    stroke_miterlimit: Option<f64>,
    stroke_dasharray: Option<Vec<Length>>,
    stroke_dashoffset: Option<f64>,
    vector_effect: Option<u8>,
    clip_path: Option<Box<str>>,
    clip_rule: Option<u8>,
    mask: Option<Box<str>>,
    marker_start: Option<Box<str>>,
    marker_mid: Option<Box<str>>,
    marker_end: Option<Box<str>>,
    #[serde(default, deserialize_with = "read_font")]
    font: Option<Box<FontAttributes>>,
    #[serde(default)]
    pointer_events: Touchable,
}

/// 0xAARRGGBB. It's negative if JavaScript made it with `|`.
#[derive(Clone, Copy)]
pub struct Rgba(pub Color);

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        i64::deserialize(deserializer).map(Self::from)
    }
}

impl From<i64> for Rgba {
    fn from(number: i64) -> Self {
        let [alpha, red, green, blue] = (number as u32).to_be_bytes();
        Self(Color::from_rgba8(red, green, blue, alpha))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBrush {
    r#type: u8,
    payload: Option<Rgba>,
    brush_ref: Option<Box<str>>,
}

impl From<RawBrush> for Option<Brush> {
    fn from(brush: RawBrush) -> Self {
        const COLOR: u8 = 0;
        const REFERENCE: u8 = 1;
        const CURRENT_COLOR: u8 = 2;
        const CONTEXT_FILL: u8 = 3;
        const CONTEXT_STROKE: u8 = 4;
        match brush.r#type {
            COLOR => brush.payload.map(|Rgba(color)| Brush::Color(color)),
            REFERENCE => brush.brush_ref.map(Brush::Reference),
            CURRENT_COLOR => Some(Brush::CurrentColor),
            CONTEXT_FILL => Some(Brush::ContextFill),
            CONTEXT_STROKE => Some(Brush::ContextStroke),
            _ => None,
        }
    }
}

fn to_fill_rule(rule: u8) -> Fill {
    if rule == 0 {
        Fill::EvenOdd
    } else {
        Fill::NonZero
    }
}

#[cfg(test)]
impl Default for Attributes {
    fn default() -> Self {
        Properties::default().into()
    }
}

impl From<Properties> for Attributes {
    fn from(properties: Properties) -> Self {
        // One that's set to nothing is only in the list.
        let is_set = |name: &str| properties.prop_list.iter().any(|set| set == name);
        Self {
            name: properties.name,
            is_hidden: properties.display.as_deref() == Some("none"),
            transform: properties.matrix.map_or(Affine::IDENTITY, Affine::new),
            opacity: properties.opacity.unwrap_or(1.0),
            color: properties.color.map(|Rgba(color)| color),
            fill: is_set("fill").then(|| properties.fill.and_then(Option::from)),
            fill_opacity: properties.fill_opacity,
            fill_rule: properties.fill_rule.map(to_fill_rule),
            stroke: is_set("stroke").then(|| properties.stroke.and_then(Option::from)),
            stroke_opacity: properties.stroke_opacity,
            stroke_width: properties.stroke_width,
            cap: properties.stroke_linecap.map(|cap| match cap {
                0 => Cap::Butt,
                1 => Cap::Round,
                _ => Cap::Square,
            }),
            join: properties.stroke_linejoin.map(|join| match join {
                0 => Join::Miter,
                1 => Join::Round,
                _ => Join::Bevel,
            }),
            miter_limit: properties.stroke_miterlimit,
            dashes: is_set("strokeDasharray")
                .then(|| properties.stroke_dasharray.unwrap_or_default().into()),
            dash_offset: is_set("strokeDashoffset")
                .then(|| properties.stroke_dashoffset.unwrap_or(0.0)),
            keeps_stroke_width: properties.vector_effect == Some(1),
            clip_path: properties.clip_path,
            clip_rule: properties.clip_rule.map(to_fill_rule),
            mask: properties.mask,
            marker_start: properties.marker_start,
            marker_mid: properties.marker_mid,
            marker_end: properties.marker_end,
            font: properties.font,
            touchable: properties.pointer_events,
        }
    }
}
