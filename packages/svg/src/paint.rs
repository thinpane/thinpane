//! Gradients and patterns.

use serde::Deserialize;
use thinpane_native::{
    Nested,
    anyrender::{Paint, PaintScene, Pattern as Tiles, Scene},
    kurbo::{Affine, Point, Rect, Size, Vec2},
    peniko::{Color, Fill, Gradient as Blend, InterpolationAlphaSpace, Mix},
};

use crate::{
    Kind, Node,
    attributes::{Brush, Rgba},
    document::{Document, Place},
    length::{Length, Reference},
    view_box::ViewBox,
};

/// What lengths are relative to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(from = "f64")]
pub enum Units {
    /// The area of what's painted, which goes from 0 to 1.
    #[default]
    Bounds,
    /// The view box.
    User,
}

impl From<f64> for Units {
    fn from(units: f64) -> Self {
        if units == 0.0 {
            Self::Bounds
        } else {
            Self::User
        }
    }
}

impl Units {
    /// Turns them into the coordinates of an element with these bounds, and says what 100% is.
    /// None if there's no area to be relative to.
    pub fn place(self, bounds: Option<Rect>, viewport: Size) -> Option<(Affine, Size)> {
        match self {
            Self::User => Some((Affine::IDENTITY, viewport)),
            Self::Bounds => {
                let bounds =
                    bounds.filter(|bounds| bounds.width() > 0.0 && bounds.height() > 0.0)?;
                let transform = Affine::translate(bounds.origin().to_vec2())
                    * Affine::scale_non_uniform(bounds.width(), bounds.height());
                Some((transform, Size::new(1.0, 1.0)))
            }
        }
    }
}

pub struct Gradient {
    shape: GradientShape,
    stops: Vec<(f32, Color)>,
    units: Units,
    transform: Affine,
}

pub enum GradientShape {
    Linear(Linear),
    Radial(Radial),
}

#[derive(Deserialize)]
pub struct Linear {
    x1: Length,
    y1: Length,
    x2: Length,
    y2: Length,
}

#[derive(Deserialize)]
pub struct Radial {
    cx: Length,
    cy: Length,
    rx: Length,
    ry: Length,
    fx: Length,
    fy: Length,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradientProperties<Shape> {
    #[serde(flatten)]
    shape: Shape,
    /// Each offset with its color after it.
    #[serde(default)]
    gradient: Vec<f64>,
    #[serde(default)]
    gradient_units: Units,
    gradient_transform: Option<[f64; 6]>,
}

impl Gradient {
    pub fn new<Shape>(
        properties: GradientProperties<Shape>,
        shape: fn(Shape) -> GradientShape,
    ) -> Self {
        let stops = properties.gradient.as_chunks().0.iter();
        Self {
            shape: shape(properties.shape),
            stops: stops
                .map(|&[offset, color]| (offset.clamp(0.0, 1.0) as f32, Rgba::from(color as i64).0))
                .collect(),
            units: properties.gradient_units,
            transform: to_affine(properties.gradient_transform),
        }
    }

    fn paint(&self, opacity: f32, bounds: Option<Rect>, viewport: Size) -> Option<Painted> {
        let &(_, last) = self.stops.last()?;
        let plain = Some((last.multiply_alpha(opacity).into(), Affine::IDENTITY));
        if self.stops.len() == 1 {
            return plain;
        }
        let (units, viewport) = self.units.place(bounds, viewport)?;
        let x = |length: Length| length.resolve(viewport, Reference::Width);
        let y = |length: Length| length.resolve(viewport, Reference::Height);
        let (blend, transform) = match &self.shape {
            GradientShape::Linear(line) => {
                let start = Point::new(x(line.x1), y(line.y1));
                let end = Point::new(x(line.x2), y(line.y2));
                if start == end {
                    return plain;
                }
                (Blend::new_linear(start, end), Affine::IDENTITY)
            }
            GradientShape::Radial(circle) => {
                let radius = |length: Length| length.resolve(viewport, Reference::Diagonal);
                let radii = Vec2::new(radius(circle.rx), radius(circle.ry));
                if radii.x <= 0.0 || radii.y <= 0.0 {
                    return plain;
                }
                let center = Vec2::new(x(circle.cx), y(circle.cy));
                let focus = Vec2::new(x(circle.fx), y(circle.fy)) - center;
                let focus = Vec2::new(focus.x / radii.x, focus.y / radii.y);
                // It can't be on the edge, or outside.
                let focus = focus * (0.999 / focus.length()).min(1.0);
                let blend = Blend::new_two_point_radial(focus.to_point(), 0.0, Point::ORIGIN, 1.0);
                let transform =
                    Affine::translate(center) * Affine::scale_non_uniform(radii.x, radii.y);
                (blend, transform)
            }
        };
        let mut blend = blend.with_stops(&*self.stops).multiply_alpha(opacity);
        blend.interpolation_alpha_space = InterpolationAlphaSpace::Unpremultiplied;
        Some((Paint::Gradient(blend), units * self.transform * transform))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pattern {
    x: Length,
    y: Length,
    width: Length,
    height: Length,
    pattern_units: Units,
    pattern_content_units: Units,
    pattern_transform: Option<[f64; 6]>,
    #[serde(flatten)]
    view_box: ViewBox,
}

fn to_affine(matrix: Option<[f64; 6]>) -> Affine {
    matrix.map_or(Affine::IDENTITY, Affine::new)
}

/// What to paint a shape with, and from its coordinates to those of the shape.
type Painted = (Paint, Affine);

impl<'a> Document<'a> {
    /// None if there's nothing to paint. `bounds` are those of what's painted, and the place is
    /// where that is.
    pub fn paint(
        &self,
        (brush, opacity): (&Brush, f32),
        color: Color,
        bounds: Option<Rect>,
        place: Place,
    ) -> Option<Painted> {
        let name = match brush {
            Brush::Color(color) => {
                return Some((color.multiply_alpha(opacity).into(), Affine::IDENTITY));
            }
            Brush::CurrentColor => {
                return Some((color.multiply_alpha(opacity).into(), Affine::IDENTITY));
            }
            Brush::Reference(name) => name,
            // Styles only have what these stand for.
            Brush::ContextFill | Brush::ContextStroke => return None,
        };
        let (node, nested, _following) = self.follow_node(name)?;
        let (paint, transform) = match &node.kind {
            Kind::Gradient(gradient) => gradient.paint(opacity, bounds, place.viewport)?,
            Kind::Pattern(pattern) => {
                self.pattern(pattern, node, nested, opacity, bounds, place.viewport)?
            }
            _ => return None,
        };
        // Skia can't paint with others.
        let determinant = transform.determinant();
        (determinant.is_finite() && determinant != 0.0).then_some((paint, transform))
    }

    fn pattern(
        &self,
        pattern: &Pattern,
        node: &'a Node,
        nested: &'a [Nested],
        opacity: f32,
        bounds: Option<Rect>,
        viewport: Size,
    ) -> Option<Painted> {
        let (units, whole) = pattern.pattern_units.place(bounds, viewport)?;
        let origin = Point::new(
            pattern.x.resolve(whole, Reference::Width),
            pattern.y.resolve(whole, Reference::Height),
        );
        let size = Size::new(
            pattern.width.resolve(whole, Reference::Width),
            pattern.height.resolve(whole, Reference::Height),
        );
        let tile = units.transform_rect_bbox(Rect::from_origin_size(origin, size));
        if size.width <= 0.0 || size.height <= 0.0 {
            return None;
        }
        // Its coordinates start at the corner of the tile.
        let (transform, viewport) = if pattern.view_box.has_area() {
            pattern.view_box.place(tile.size())?
        } else {
            let (units, viewport) = pattern.pattern_content_units.place(bounds, viewport)?;
            let [width, _, _, height, _, _] = units.as_coeffs();
            (Affine::scale_non_uniform(width, height), viewport)
        };
        let visible = tile.size().to_rect();
        let mut scene = Scene::new();
        if opacity < 1.0 {
            let clip = Fill::NonZero;
            scene.push_layer(
                clip,
                Mix::Normal,
                opacity,
                Affine::IDENTITY,
                &visible,
                None,
                None,
            );
        }
        let place = Place {
            transform,
            viewport,
            visible,
        };
        let style = self.style.inside(&node.attributes);
        self.draw_all(&mut scene, nested, place, &style);
        if opacity < 1.0 {
            scene.pop_layer();
        }
        Some((
            Paint::Pattern(Tiles::new(scene, visible)),
            to_affine(pattern.pattern_transform) * Affine::translate(tile.origin().to_vec2()),
        ))
    }
}
