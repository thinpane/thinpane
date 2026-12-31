//! What's at the corners of lines, like the heads of arrows.

use serde::{Deserialize, Deserializer, de::Error};
use thinpane_native::{
    anyrender::{PaintScene, Scene},
    kurbo::{Affine, BezPath, PathEl, Point, Size, Vec2},
    peniko::Fill,
};

use crate::{
    Kind,
    document::{Document, Place},
    length::{Length, Reference},
    style::Style,
    view_box::ViewBox,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    ref_x: Length,
    ref_y: Length,
    marker_width: Length,
    marker_height: Length,
    marker_units: Units,
    orient: Orient,
    #[serde(flatten)]
    view_box: ViewBox,
}

#[derive(PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Units {
    /// As large as the line is wide.
    StrokeWidth,
    UserSpaceOnUse,
}

enum Orient {
    /// In radians.
    Fixed(f64),
    Along,
    /// The one at the start points away from the line.
    AlongReversed,
}

impl<'de> Deserialize<'de> for Orient {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.trim() {
            "auto" => Self::Along,
            "auto-start-reverse" => Self::AlongReversed,
            angle => {
                let degrees = angle.strip_suffix("deg").unwrap_or(angle).parse::<f64>();
                let degrees = degrees
                    .map_err(|_| D::Error::custom(format!("{angle:?} isn't a direction")))?;
                Self::Fixed(degrees.to_radians())
            }
        })
    }
}

/// Where a line starts, ends or has a corner.
#[derive(Debug, PartialEq)]
struct Corner {
    point: Point,
    /// Of the lines on both sides, one long. Zero if there's none.
    before: Vec2,
    after: Vec2,
}

impl Corner {
    fn angle(&self) -> f64 {
        (self.before + self.after).atan2()
    }
}

/// Curves made from arcs have more corners than the arcs, like on phones.
fn corners(outline: &BezPath) -> Vec<Corner> {
    let direction = |points: &[Point]| {
        let mut lines = points.windows(2).map(|points| points[1] - points[0]);
        let line = lines.find(|line| line.hypot2() > 1e-12);
        line.map_or(Vec2::ZERO, Vec2::normalize)
    };
    let mut corners: Vec<Corner> = Vec::new();
    let mut start = 0;
    for element in outline.elements() {
        let last = corners.last().map_or(Point::ORIGIN, |corner| corner.point);
        let points = match *element {
            PathEl::MoveTo(point) => {
                start = corners.len();
                corners.push(Corner {
                    point,
                    before: Vec2::ZERO,
                    after: Vec2::ZERO,
                });
                continue;
            }
            PathEl::LineTo(end) => vec![last, end],
            PathEl::QuadTo(control, end) => vec![last, control, end],
            PathEl::CurveTo(first, second, end) => vec![last, first, second, end],
            PathEl::ClosePath => vec![last, corners[start].point],
        };
        let after = direction(&points);
        let backwards: Vec<_> = points.iter().rev().copied().collect();
        let before = -direction(&backwards);
        if let Some(corner) = corners.last_mut() {
            corner.after = after;
        }
        let mut corner = Corner {
            point: points[points.len() - 1],
            before,
            after: Vec2::ZERO,
        };
        if *element == PathEl::ClosePath {
            // Lines often go back to the start before it.
            if after == Vec2::ZERO {
                corner.before = corners[corners.len() - 1].before;
            }
            corners[start].before = corner.before;
            corner.after = corners[start].after;
        }
        corners.push(corner);
    }
    corners
}

impl<'a> Document<'a> {
    pub fn draw_markers(
        &self,
        scene: &mut Scene,
        outline: &BezPath,
        place: Place,
        style: &Style<'a>,
    ) {
        let markers = style.markers;
        if markers.start.or(markers.mid).or(markers.end).is_none() || style.is_silhouette() {
            return;
        }
        let corners = corners(outline);
        let last = corners.len() - 1;
        for (index, corner) in corners.iter().enumerate() {
            // One at the start and one at the end can be at the same corner.
            let names = [
                (index == 0).then_some(markers.start).flatten(),
                (index != 0 && index != last)
                    .then_some(markers.mid)
                    .flatten(),
                (index == last).then_some(markers.end).flatten(),
            ];
            for (which, name) in names.into_iter().enumerate() {
                if let Some(name) = name {
                    self.draw_marker(scene, name, corner, which == 0, place, style);
                }
            }
        }
    }

    fn draw_marker(
        &self,
        scene: &mut Scene,
        name: &str,
        corner: &Corner,
        is_start: bool,
        place: Place,
        style: &Style<'a>,
    ) {
        let Some((node, nested, _following)) = self.follow_node(name) else {
            return;
        };
        let Kind::Marker(marker) = &node.kind else {
            return;
        };
        let size = Size::new(
            place.resolve(marker.marker_width, Reference::Width),
            place.resolve(marker.marker_height, Reference::Height),
        );
        let Some((inside, viewport)) = marker.view_box.place(size) else {
            return;
        };
        let angle = match marker.orient {
            Orient::Fixed(angle) => angle,
            Orient::AlongReversed if is_start => corner.angle() + std::f64::consts::PI,
            Orient::Along | Orient::AlongReversed => corner.angle(),
        };
        let scale = if marker.marker_units == Units::StrokeWidth {
            style.line(place.viewport).width
        } else {
            1.0
        };
        let reference = inside
            * Point::new(
                marker.ref_x.resolve(viewport, Reference::Width),
                marker.ref_y.resolve(viewport, Reference::Height),
            );
        let transform = place.transform
            * Affine::translate(corner.point.to_vec2())
            * Affine::rotate(angle)
            * Affine::scale(scale)
            * Affine::translate(-reference.to_vec2());
        scene.push_clip_layer(Fill::NonZero, transform, &size.to_rect());
        let place = Place {
            transform: transform * inside,
            viewport,
            ..place
        };
        let style = self.style.clone().with_context(style);
        self.draw_all(scene, nested, place, &style.inside(&node.attributes));
        scene.pop_layer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn angles(path: &str) -> Vec<f64> {
        let corners = corners(&BezPath::from_svg(path).unwrap());
        corners
            .iter()
            .map(|corner| corner.angle().to_degrees().round())
            .collect()
    }

    #[test]
    fn follows_lines() {
        assert_eq!(angles("M0 0h10v10"), [0.0, 45.0, 90.0]);
        // The start of a curve can be the same as its first control point.
        assert_eq!(angles("M0 0C0 0 0 10 10 10"), [90.0, 0.0]);
        // Closed ones have a corner where they meet.
        assert_eq!(
            angles("M0 0h10v10h-10z"),
            [-45.0, 45.0, 135.0, -135.0, -45.0]
        );
        assert_eq!(angles("M0 0h10v10h-10v-10z")[0], -45.0);
    }
}
