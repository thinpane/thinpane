//! What every element can have.

use components::{
    kurbo::{Affine, Cap, Join},
    peniko::{Color, Fill},
};
use serde::{Deserialize, Deserializer};

use crate::length::Length;

/// Those that aren't there come from the elements around.
#[derive(Deserialize)]
#[serde(from = "Properties")]
pub struct Attributes {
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
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Brush {
    Color(Color),
    CurrentColor,
}

/// As they're in JavaScript, with numbers for most of what can only be a few things.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Properties {
    /// Names those that the element sets itself, as others have a default instead.
    #[serde(default)]
    prop_list: Vec<String>,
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
}

/// 0xAARRGGBB. It's negative if JavaScript made it with `|`.
#[derive(Clone, Copy)]
pub struct Rgba(pub Color);

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let number = i64::deserialize(deserializer)?;
        let [alpha, red, green, blue] = (number as u32).to_be_bytes();
        Ok(Self(Color::from_rgba8(red, green, blue, alpha)))
    }
}

#[derive(Deserialize)]
struct RawBrush {
    r#type: u8,
    payload: Option<Rgba>,
}

impl From<RawBrush> for Option<Brush> {
    fn from(brush: RawBrush) -> Self {
        const COLOR: u8 = 0;
        const CURRENT_COLOR: u8 = 2;
        match brush.r#type {
            COLOR => brush.payload.map(|Rgba(color)| Brush::Color(color)),
            CURRENT_COLOR => Some(Brush::CurrentColor),
            _ => None,
        }
    }
}

pub fn to_fill_rule(rule: u8) -> Fill {
    if rule == 0 {
        Fill::EvenOdd
    } else {
        Fill::NonZero
    }
}

impl From<Properties> for Attributes {
    fn from(properties: Properties) -> Self {
        // One that's set to nothing is only in the list.
        let is_set = |name: &str| properties.prop_list.iter().any(|set| set == name);
        Self {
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
        }
    }
}
