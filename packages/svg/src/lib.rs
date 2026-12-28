//! Draws the native components of `react-native-svg`. Its JavaScript stays as it is, and has
//! already read the attributes: transforms are matrices, and colors numbers.

mod attributes;
mod draw;
mod length;
mod shape;
mod style;
mod view_box;

use components::Component;
use serde::{Deserialize, de::DeserializeOwned};

use attributes::Attributes;
use draw::Svg;
use shape::Shape;

/// What's inside of an `Svg`.
struct Node {
    attributes: Attributes,
    kind: Kind,
}

enum Kind {
    Group,
    /// Only shown where something else refers to it.
    Definitions,
    Shape(Shape),
}

/// Those of every element, and those of its own.
#[derive(Deserialize)]
struct Properties<Own> {
    #[serde(flatten)]
    attributes: Attributes,
    #[serde(flatten)]
    own: Own,
}

/// For [`App::components`](https://github.com/thinpane/thinpane).
pub fn components() -> Vec<Component> {
    vec![
        Component::view("RNSVGSvgView", |svg: Svg| svg),
        plain("RNSVGGroup", || Kind::Group),
        plain("RNSVGDefs", || Kind::Definitions),
        shape("RNSVGPath", Shape::Path),
        shape("RNSVGRect", Shape::Rect),
        shape("RNSVGCircle", Shape::Circle),
        shape("RNSVGEllipse", Shape::Ellipse),
        shape("RNSVGLine", Shape::Line),
    ]
}

fn plain(name: &'static str, kind: fn() -> Kind) -> Component {
    Component::nested(name, move |attributes| Node {
        attributes,
        kind: kind(),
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
