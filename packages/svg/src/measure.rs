//! What JavaScript can ask about elements, like `getBBox`.

use components::{
    Module, Nested,
    kurbo::{Affine, BezPath, ParamCurve, ParamCurveArclen, PathSeg, Point, Rect},
    peniko::Fill,
    with_rendered,
};
use serde::{Deserialize, Serialize};

use crate::{
    Kind, Node, Svg,
    clip::Clip,
    document::{Document, Place},
    find::contains,
    style::Style,
};

/// For `App::modules`.
pub fn module() -> Module {
    Module::new("RNSVGRenderableModule")
        .function("getBBox", |tag: Tag, parts: BoxParts| {
            Ok(with_element(tag, |document, element| {
                Area::from(document.measured_box(element, &parts))
            }))
        })
        .function("getCTM", |tag: Tag| Ok(with_element(tag, matrix)))
        // Also only that to the `Svg`, like on phones.
        .function("getScreenCTM", |tag: Tag| Ok(with_element(tag, matrix)))
        .function("isPointInFill", |tag: Tag, at: At| {
            let is_in = with_element(tag, |document, element| {
                let rule = match element.node.kind {
                    Kind::Shape(_) => element.style.fill_rule(),
                    _ => Fill::NonZero,
                };
                contains(&document.outline(element), rule, at.into())
            });
            Ok(is_in.unwrap_or_default())
        })
        .function("isPointInStroke", |tag: Tag, at: At| {
            let is_in = with_element(tag, |document, element| {
                let Element { place, style, .. } = element;
                let outline = document.outline(element);
                document.is_on_stroke(element.node, &outline, *place, style, at.into())
            });
            Ok(is_in.unwrap_or_default())
        })
        .function("getTotalLength", |tag: Tag| {
            let length = with_element(tag, |document, element| {
                let outline = document.outline(element);
                let lengths = outline.segments().map(|segment| segment.arclen(ACCURACY));
                lengths.sum::<f64>()
            });
            Ok(length.unwrap_or_default())
        })
        .function("getPointAtLength", |tag: Tag, along: Along| {
            Ok(with_element(tag, |document, element| {
                point_along(&document.outline(element), along.length)
            }))
        })
}

/// None if the element isn't there any more.
type Tag = Option<i32>;

const ACCURACY: f64 = 1e-3;

#[derive(Deserialize)]
#[serde(default)]
struct BoxParts {
    fill: bool,
    stroke: bool,
    clipped: bool,
}

impl Default for BoxParts {
    fn default() -> Self {
        Self {
            fill: true,
            stroke: true,
            clipped: true,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct At {
    x: f64,
    y: f64,
}

impl From<At> for Point {
    fn from(at: At) -> Self {
        Self::new(at.x, at.y)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Along {
    length: f64,
}

#[derive(Serialize)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<Rect> for Area {
    fn from(area: Rect) -> Self {
        Self {
            x: area.x0,
            y: area.y0,
            width: area.width(),
            height: area.height(),
        }
    }
}

#[derive(Serialize)]
struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

fn matrix(_: &Document, element: &Element) -> Matrix {
    let [a, b, c, d, e, f] = element.place.transform.as_coeffs();
    Matrix { a, b, c, d, e, f }
}

#[derive(Debug, PartialEq, Serialize)]
struct PointAlong {
    x: f64,
    y: f64,
    /// Of the line there, in radians.
    angle: f64,
}

fn point_along(outline: &BezPath, length: f64) -> Option<PointAlong> {
    let mut left = length.max(0.0);
    let mut last = None;
    for segment in outline.segments() {
        let length = segment.arclen(ACCURACY);
        if left <= length {
            let at = segment.inv_arclen(left, ACCURACY);
            return Some(point_at(&segment, at));
        }
        left -= length;
        last = Some(segment);
    }
    last.map(|segment| point_at(&segment, 1.0))
}

fn point_at(segment: &PathSeg, at: f64) -> PointAlong {
    const NEAR: f64 = 1e-3;
    let point = segment.eval(at);
    let along = segment.eval((at + NEAR).min(1.0)) - segment.eval((at - NEAR).max(0.0));
    PointAlong {
        x: point.x,
        y: point.y,
        angle: along.atan2(),
    }
}

/// One that was looked up.
struct Element<'a> {
    node: &'a Node,
    nested: &'a [Nested],
    /// With its own transform.
    place: Place,
    style: Style<'a>,
}

fn with_element<T>(
    tag: Tag,
    then: impl for<'a> FnOnce(&Document<'a>, &Element<'a>) -> T,
) -> Option<T> {
    with_rendered(tag?, |view, context| {
        let svg = view.get::<Svg>()?;
        let place = svg.place(context)?;
        let document = Document::new(context, svg.style(&Style::default()));
        let element = document.look_up(context.nested, place, &document.style, tag?)?;
        Some(then(&document, &element))
    })?
}

impl<'a> Document<'a> {
    fn look_up(
        &self,
        elements: &'a [Nested],
        place: Place,
        style: &Style<'a>,
        tag: i32,
    ) -> Option<Element<'a>> {
        elements.iter().find_map(|element| {
            if let Some(svg) = element.get::<Svg>() {
                let contents = Self::svg(svg, &element.nested, place)?;
                let style = svg.style(style);
                return self.look_up(contents.elements, contents.place, &style, tag);
            }
            let node = element.get::<Node>()?;
            let mut place = place;
            place.transform *= node.attributes.transform;
            let style = style.inside(&node.attributes);
            if matches!(node.kind, Kind::Text(_)) && !style.is_in_text {
                self.place_text(node, &element.nested, place, &style);
            }
            if element.tag == tag {
                return Some(Element {
                    node,
                    nested: &element.nested,
                    place,
                    style,
                });
            }
            self.look_up(&element.nested, place, &style.for_contents(node), tag)
        })
    }

    /// In its own coordinates, like all of these.
    fn measured_box(&self, element: &Element<'a>, parts: &BoxParts) -> Rect {
        let Element { node, nested, .. } = *element;
        let place = Place {
            transform: Affine::IDENTITY,
            ..element.place
        };
        let style = &element.style;
        if !parts.fill && !parts.stroke {
            return Rect::ZERO;
        }
        let bounds = self.bounds(node, nested, place, style, parts.stroke);
        let bounds = bounds.unwrap_or_default();
        if !parts.clipped {
            return bounds;
        }
        let clip = match self.clip(node, place, style) {
            Clip::Nothing => return bounds,
            Clip::Everything => None,
            Clip::Path(_, path) => Some(components::kurbo::Shape::bounding_box(&path)),
            Clip::Shapes(clip, shapes, _following) => {
                let bounds = self.bounds(clip, shapes, place, &style.silhouette(), false);
                bounds.map(|bounds| clip.attributes.transform.transform_rect_bbox(bounds))
            }
        };
        let clipped = clip.map(|clip| bounds.intersect(clip));
        clipped
            .filter(|clipped| !clipped.is_zero_area())
            .unwrap_or_default()
    }

    /// Without its stroke, and with those of what's in it.
    fn outline(&self, element: &Element<'a>) -> BezPath {
        let place = Place {
            transform: Affine::IDENTITY,
            ..element.place
        };
        let mut outline = BezPath::new();
        self.add_outline(
            element.node,
            element.nested,
            place,
            &element.style,
            &mut outline,
        );
        outline
    }

    fn add_outline(
        &self,
        node: &'a Node,
        nested: &'a [Nested],
        place: Place,
        style: &Style<'a>,
        outline: &mut BezPath,
    ) {
        match &node.kind {
            Kind::Shape(shape) => {
                outline.extend(place.transform * &*shape.outline(place.viewport));
                return;
            }
            Kind::Image(image) => {
                let area = components::kurbo::Shape::to_path(&image.area(place), ACCURACY);
                outline.extend(place.transform * area);
                return;
            }
            Kind::Text(_) => {
                if !style.is_in_text {
                    self.place_text(node, nested, place, style);
                }
                if let Some(text) = self.placed_text(node) {
                    outline.extend(place.transform * &text.outline);
                    return;
                }
            }
            _ => {}
        }
        let style = style.for_contents(node);
        self.enter(node, nested, place, |contents| {
            for element in contents.elements {
                if let Some(node) = element.get::<Node>()
                    && !node.attributes.is_hidden
                    && node.kind.is_visible()
                {
                    let mut place = contents.place;
                    place.transform *= node.attributes.transform;
                    let style = style.inside(&node.attributes);
                    self.add_outline(node, &element.nested, place, &style, outline);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn goes_along_paths() {
        let path = BezPath::from_svg("M0 0h10v10M50 50h10").unwrap();
        let along = |length| {
            let PointAlong { x, y, angle } = point_along(&path, length).unwrap();
            let round = |number: f64| (number * 100.0).round() / 100.0;
            (round(x), round(y), round(angle))
        };
        let down = (FRAC_PI_2 * 100.0).round() / 100.0;
        assert_eq!(along(-1.0), (0.0, 0.0, 0.0));
        assert_eq!(along(4.0), (4.0, 0.0, 0.0));
        assert_eq!(along(14.0), (10.0, 4.0, down));
        assert_eq!(along(25.0), (55.0, 50.0, 0.0));
        assert_eq!(along(99.0), (60.0, 50.0, 0.0));
        assert_eq!(point_along(&BezPath::new(), 1.0), None);
    }
}
