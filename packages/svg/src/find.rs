//! Finds what's at a point, for presses.

use serde::Deserialize;
use thinpane_native::{
    Nested,
    kurbo::{BezPath, PathEl, Point, Shape as _, Stroke, StrokeOpts},
    peniko::Fill,
};

use crate::{
    Kind, Node, Svg,
    clip::Clip,
    document::{Document, Place},
    style::Style,
};

/// What can be pressed of an element.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(from = "String")]
pub enum Touchable {
    #[default]
    All,
    Nothing,
    /// Not what's in it.
    Itself,
    OnlyNested,
}

impl From<String> for Touchable {
    fn from(value: String) -> Self {
        match value.as_str() {
            "none" => Self::Nothing,
            "box-only" => Self::Itself,
            "box-none" => Self::OnlyNested,
            _ => Self::All,
        }
    }
}

impl<'a> Document<'a> {
    /// The tag of the frontmost of these at a point, which is in the coordinates of what the
    /// whole drawing is in.
    pub fn find(
        &self,
        elements: &'a [Nested],
        place: Place,
        style: &Style<'a>,
        point: Point,
    ) -> Option<i32> {
        elements.iter().rev().find_map(|element| {
            if let Some(node) = element.get::<Node>() {
                return self.find_node(element, node, place, style, point);
            }
            let svg = element.get::<Svg>()?;
            let contents = Self::svg(svg, &element.nested, place)?;
            if contents.cuts_off(place, point) {
                return None;
            }
            self.find(contents.elements, contents.place, &svg.style(style), point)
        })
    }

    fn find_node(
        &self,
        element: &'a Nested,
        node: &'a Node,
        mut place: Place,
        style: &Style<'a>,
        point: Point,
    ) -> Option<i32> {
        let attributes = &node.attributes;
        let touchable = if style.is_silhouette() {
            Touchable::All
        } else {
            attributes.touchable
        };
        place.transform *= attributes.transform;
        if attributes.is_hidden
            || !node.kind.is_visible()
            || touchable == Touchable::Nothing
            || place.transform.determinant() == 0.0
        {
            return None;
        }
        let style = style.inside(attributes);
        if self.is_cut_off(node, place, &style, point) {
            return None;
        }
        let itself = (touchable != Touchable::OnlyNested).then_some(element.tag);
        let own = place.transform.inverse() * point;
        match &node.kind {
            Kind::Shape(shape) => {
                let outline = shape.outline(place.viewport);
                let is_hit = contains(&outline, style.fill_rule(), own)
                    || self.is_on_stroke(node, &outline, place, &style, own);
                return itself.filter(|_| is_hit);
            }
            Kind::Image(image) => {
                let is_hit = !style.is_silhouette() && image.area(place).contains(own);
                return itself.filter(|_| is_hit);
            }
            Kind::Text(_) => {
                if !style.is_in_text {
                    self.place_text(node, &element.nested, place, &style);
                }
                if let Some(text) = self.placed_text(node) {
                    return itself.filter(|_| text.contains(own));
                }
            }
            _ => {}
        }
        let mut found = None;
        let style = style.for_contents(node);
        self.enter(node, &element.nested, place, |contents| {
            if !contents.cuts_off(place, point) {
                found = self.find(contents.elements, contents.place, &style, point);
            }
        });
        // What it uses is also somewhere else.
        if matches!(node.kind, Kind::Use(_)) || touchable == Touchable::Itself {
            return found.and(itself);
        }
        found
    }

    /// Whether the clip path of an element cuts off what's at a point.
    fn is_cut_off(
        &self,
        node: &'a Node,
        mut place: Place,
        style: &Style<'a>,
        point: Point,
    ) -> bool {
        match self.clip(node, place, style) {
            Clip::Nothing => false,
            Clip::Everything => true,
            Clip::Path(rule, path) => !contains(&path, rule, point),
            Clip::Shapes(clip, shapes, _following) => {
                place.transform *= clip.attributes.transform;
                let style = style.silhouette().inside(&clip.attributes);
                self.is_cut_off(clip, place, &style, point)
                    || self.find(shapes, place, &style, point).is_none()
            }
        }
    }

    /// The point is in the coordinates of the element.
    pub fn is_on_stroke(
        &self,
        node: &Node,
        outline: &BezPath,
        place: Place,
        style: &Style,
        point: Point,
    ) -> bool {
        if style.stroke().is_none() {
            return false;
        }
        // Between dashes counts too, as they're hard to hit.
        let line = Stroke {
            dash_pattern: Default::default(),
            ..style.line(place.viewport)
        };
        if node.attributes.keeps_stroke_width {
            let outline = place.transform * outline;
            return is_on_line(&outline, &line, place.transform * point);
        }
        is_on_line(outline, &line, point)
    }
}

fn is_on_line(outline: &BezPath, line: &Stroke, point: Point) -> bool {
    // How far corners and ends can reach.
    let reach = line.width * line.miter_limit.max(1.0);
    outline
        .control_box()
        .inflate(reach, reach)
        .contains(point)
        .then(|| stroke(outline, line))
        .is_some_and(|stroke| stroke.contains(point))
}

/// The outline of a line along another.
pub fn stroke(outline: &BezPath, line: &Stroke) -> BezPath {
    const TOLERANCE: f64 = 0.01;
    thinpane_native::kurbo::stroke(outline, line, &StrokeOpts::default(), TOLERANCE)
}

/// Whether a path has a point in it once it's filled, which closes it.
pub fn contains(path: &BezPath, rule: Fill, point: Point) -> bool {
    if !path.control_box().contains(point) {
        return false;
    }
    let mut closed = BezPath::new();
    for element in path {
        if matches!(element, PathEl::MoveTo(_)) && !closed.is_empty() {
            closed.close_path();
        }
        closed.push(element);
    }
    closed.close_path();
    let winding = closed.winding(point);
    match rule {
        Fill::NonZero => winding != 0,
        Fill::EvenOdd => winding % 2 != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_open_paths() {
        // A square with a smaller one in it, both without their last side.
        let path = BezPath::from_svg("M0 0h10v10h-10M3 3h4v4h-4").unwrap();
        let has = |rule, x, y| contains(&path, rule, Point::new(x, y));
        assert!(has(Fill::NonZero, 1.0, 5.0) && has(Fill::NonZero, 5.0, 5.0));
        assert!(has(Fill::EvenOdd, 1.0, 5.0) && !has(Fill::EvenOdd, 5.0, 5.0));
        assert!(!has(Fill::NonZero, 11.0, 5.0));
        assert!(!contains(&BezPath::new(), Fill::NonZero, Point::ORIGIN));
    }

    #[test]
    fn finds_lines() {
        let path = BezPath::from_svg("M0 0h10").unwrap();
        let line = Stroke::new(4.0);
        assert!(is_on_line(&path, &line, Point::new(5.0, 1.5)));
        assert!(!is_on_line(&path, &line, Point::new(5.0, 2.5)));
    }
}
