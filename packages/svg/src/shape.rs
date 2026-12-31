//! The outlines of shapes.

use std::{borrow::Cow, f64::consts::FRAC_PI_2};

use serde::{Deserialize, Deserializer, de::Error};
use thinpane_native::kurbo::{self, Affine, Arc, BezPath, PathEl, Point, Shape as _, Size, Vec2};

use crate::length::{Length, Reference};

pub enum Shape {
    Path(Path),
    Rect(Rect),
    Circle(Circle),
    Ellipse(Ellipse),
    Line(Line),
}

#[derive(Deserialize)]
pub struct Path {
    #[serde(default, deserialize_with = "read_path")]
    d: BezPath,
}

fn read_path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BezPath, D::Error> {
    let data = String::deserialize(deserializer)?;
    if data.trim() == "none" {
        return Ok(BezPath::new());
    }
    BezPath::from_svg(&data).map_err(|error| D::Error::custom(format!("in its path, {error}")))
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Rect {
    x: Length,
    y: Length,
    width: Length,
    height: Length,
    rx: Option<Length>,
    ry: Option<Length>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Circle {
    cx: Length,
    cy: Length,
    r: Length,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Ellipse {
    cx: Length,
    cy: Length,
    rx: Option<Length>,
    ry: Option<Length>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Line {
    x1: Length,
    y1: Length,
    x2: Length,
    y2: Length,
}

impl Shape {
    /// Only those can have markers.
    pub fn has_corners(&self) -> bool {
        matches!(self, Self::Path(_) | Self::Line(_))
    }

    /// In the coordinates of a view box of this size. Empty if there's nothing to see.
    pub fn outline(&self, viewport: Size) -> Cow<'_, BezPath> {
        let x = |length: Length| length.resolve(viewport, Reference::Width);
        let y = |length: Length| length.resolve(viewport, Reference::Height);
        // Without one of the radii, it's round.
        let radii = |rx: Option<Length>, ry: Option<Length>| {
            let [rx, ry] = [rx.map(x), ry.map(y)];
            Vec2::new(rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0))
        };
        Cow::Owned(match self {
            Self::Path(path) => return Cow::Borrowed(&path.d),
            Self::Rect(rect) => {
                let size = Size::new(x(rect.width), y(rect.height));
                let area = kurbo::Rect::from_origin_size((x(rect.x), y(rect.y)), size);
                rounded(area, radii(rect.rx, rect.ry))
            }
            Self::Circle(circle) => {
                let radius = circle.r.resolve(viewport, Reference::Diagonal);
                ellipse((x(circle.cx), y(circle.cy)), Vec2::new(radius, radius))
            }
            Self::Ellipse(shape) => ellipse((x(shape.cx), y(shape.cy)), radii(shape.rx, shape.ry)),
            Self::Line(line) => {
                let mut path = BezPath::new();
                path.move_to((x(line.x1), y(line.y1)));
                path.line_to((x(line.x2), y(line.y2)));
                path
            }
        })
    }
}

fn ellipse(center: impl Into<Point>, radii: Vec2) -> BezPath {
    if radii.x <= 0.0 || radii.y <= 0.0 {
        return BezPath::new();
    }
    let place =
        Affine::translate(center.into().to_vec2()) * Affine::scale_non_uniform(radii.x, radii.y);
    let tolerance = TOLERANCE / radii.x.max(radii.y);
    place * kurbo::Circle::new(Point::ORIGIN, 1.0).to_path(tolerance)
}

/// How far curves may be off. Kurbo is never off by more than a part of the radius either, so
/// it's fine for small drawings that are shown large.
const TOLERANCE: f64 = 0.1;

fn rounded(area: kurbo::Rect, radii: Vec2) -> BezPath {
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return BezPath::new();
    }
    if radii.x <= 0.0 || radii.y <= 0.0 {
        return area.to_path(TOLERANCE);
    }
    let radii = Vec2::new(
        radii.x.min(area.width() / 2.0),
        radii.y.min(area.height() / 2.0),
    );
    // Clockwise from the top left, which is where dashes start.
    let mut path = BezPath::new();
    path.move_to((area.x0 + radii.x, area.y0));
    let inner = area.inset((-radii.x, -radii.y));
    let mut angle = -FRAC_PI_2;
    for corner in [
        Point::new(inner.x1, inner.y0),
        Point::new(inner.x1, inner.y1),
        Point::new(inner.x0, inner.y1),
        Point::new(inner.x0, inner.y0),
    ] {
        let arc = Arc::new(corner, radii, angle, FRAC_PI_2, 0.0);
        for element in arc.path_elements(TOLERANCE) {
            match element {
                PathEl::MoveTo(start) => path.line_to(start),
                element => path.push(element),
            }
        }
        angle += FRAC_PI_2;
    }
    path.close_path();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Size = Size::new(200.0, 100.0);

    #[test]
    fn follows_the_view_box() {
        let half = Length::Relative(0.5);
        let ellipse = Shape::Ellipse(Ellipse {
            cx: half,
            cy: half,
            rx: Some(Length::Absolute(20.0)),
            ry: None,
        });
        let bounds = ellipse.outline(VIEWPORT).bounding_box();
        assert!((bounds.x0 - 80.0).abs() < 0.01 && (bounds.y1 - 70.0).abs() < 0.01);
    }

    #[test]
    fn rounds_corners_only_as_far_as_they_fit() {
        let rect = Shape::Rect(Rect {
            width: Length::Absolute(40.0),
            height: Length::Absolute(20.0),
            rx: Some(Length::Absolute(100.0)),
            ry: Some(Length::Absolute(5.0)),
            ..Rect::default()
        });
        let path = rect.outline(VIEWPORT);
        // An ellipse's half on each side, and 10 straight in between.
        let area = 2.0 * 5.0 * 20.0 * std::f64::consts::PI / 2.0 + 40.0 * 10.0;
        assert!((path.area() - area).abs() < 1.0, "{}", path.area());
        assert_eq!(path.elements()[0], PathEl::MoveTo(Point::new(20.0, 0.0)));
    }
}
