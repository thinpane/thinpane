//! Draws the native components of `react-native-svg`. Its JavaScript stays as it is, and has
//! already read the attributes: transforms are matrices, and colors numbers.

mod attributes;
mod clip;
mod document;
mod draw;
mod find;
mod font;
mod image;
mod length;
mod marker;
mod measure;
mod paint;
mod shape;
mod style;
mod text;
mod view_box;

use serde::{Deserialize, de::DeserializeOwned};
use thinpane_native::{Component, Context, Native};

use attributes::{Attributes, Rgba};
use clip::Mask;
use document::Place;
use image::Image;
use length::Length;
use marker::Marker;
use paint::{Gradient, GradientShape, Pattern};
use shape::Shape;
use style::Style;
use text::Text;
use view_box::ViewBox;

/// It can also be in another one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Svg {
    /// Its size in another one. Otherwise its style says it.
    bb_width: Option<Length>,
    bb_height: Option<Length>,
    color: Option<Rgba>,
    #[serde(flatten)]
    view_box: ViewBox,
}

impl Svg {
    fn width(&self) -> Length {
        self.bb_width.unwrap_or(Length::FULL)
    }

    fn height(&self) -> Length {
        self.bb_height.unwrap_or(Length::FULL)
    }

    /// Where what's inside is, if this isn't in another one. None if there's nothing to see.
    fn place(&self, context: &Context) -> Option<Place> {
        let (transform, viewport) = self.view_box.place(context.size)?;
        Some(Place {
            transform,
            viewport,
            visible: context.size.to_rect(),
        })
    }

    /// For what's inside, given the one around it.
    fn style<'a>(&self, around: &Style<'a>) -> Style<'a> {
        let mut style = around.clone();
        if let Some(Rgba(color)) = self.color {
            style.color = color;
        }
        style
    }
}

/// What's inside of an `Svg`.
struct Node {
    attributes: Attributes,
    kind: Kind,
}

enum Kind {
    Group,
    Shape(Shape),
    Text(Text),
    Image(Image),
    Use(Use),
    // The others are only shown where something refers to what's in them.
    Definitions,
    Symbol(ViewBox),
    ClipPath,
    Mask(Mask),
    Marker(Marker),
    Gradient(Gradient),
    Pattern(Pattern),
}

impl Kind {
    fn is_visible(&self) -> bool {
        matches!(
            self,
            Self::Group | Self::Shape(_) | Self::Text(_) | Self::Image(_) | Self::Use(_)
        )
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Use {
    href: Option<Box<str>>,
    x: Length,
    y: Length,
    width: Length,
    height: Length,
}

/// Those of every element, and those of its own.
#[derive(Deserialize)]
struct Properties<Own> {
    #[serde(flatten)]
    attributes: Attributes,
    #[serde(flatten)]
    own: Own,
}

/// For `App::native`.
pub fn native() -> Native {
    Native {
        modules: vec![measure::module()],
        components: components(),
    }
}

fn components() -> Vec<Component> {
    vec![
        Component::view("RNSVGSvgView", |svg: Svg| svg),
        plain("RNSVGGroup", || Kind::Group),
        shape("RNSVGPath", Shape::Path),
        shape("RNSVGRect", Shape::Rect),
        shape("RNSVGCircle", Shape::Circle),
        shape("RNSVGEllipse", Shape::Ellipse),
        shape("RNSVGLine", Shape::Line),
        element("RNSVGText", Kind::Text),
        element("RNSVGTSpan", Kind::Text),
        element("RNSVGImage", Kind::Image),
        element("RNSVGUse", Kind::Use),
        plain("RNSVGDefs", || Kind::Definitions),
        element("RNSVGSymbol", Kind::Symbol),
        plain("RNSVGClipPath", || Kind::ClipPath),
        element("RNSVGMask", Kind::Mask),
        element("RNSVGMarker", Kind::Marker),
        gradient("RNSVGLinearGradient", GradientShape::Linear),
        gradient("RNSVGRadialGradient", GradientShape::Radial),
        element("RNSVGPattern", Kind::Pattern),
    ]
}

fn plain(name: &'static str, kind: fn() -> Kind) -> Component {
    Component::nested(name, move |attributes| Node {
        attributes,
        kind: kind(),
    })
}

fn element<Own: DeserializeOwned + 'static>(
    name: &'static str,
    kind: fn(Own) -> Kind,
) -> Component {
    Component::nested(name, move |Properties { attributes, own }| Node {
        attributes,
        kind: kind(own),
    })
}

fn shape<Own: DeserializeOwned + 'static>(
    name: &'static str,
    shape: fn(Own) -> Shape,
) -> Component {
    Component::nested(name, move |Properties { attributes, own }| Node {
        attributes,
        kind: Kind::Shape(shape(own)),
    })
}

fn gradient<Own: DeserializeOwned + 'static>(
    name: &'static str,
    shape: fn(Own) -> GradientShape,
) -> Component {
    Component::nested(name, move |Properties { attributes, own }| Node {
        attributes,
        kind: Kind::Gradient(Gradient::new(own, shape)),
    })
}
