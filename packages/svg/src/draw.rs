//! Draws all that's in an `Svg`.

use components::{
    Nested, View,
    anyrender::{AntiAliasing, PaintScene, Scene},
    kurbo::{Affine, BezPath, Rect, Size},
    peniko::{Fill, Mix},
};
use serde::Deserialize;

use crate::{
    Kind, Node,
    attributes::Rgba,
    length::{Length, Reference},
    style::Style,
    view_box::ViewBox,
};

/// It can also be in another one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Svg {
    /// Its size in another one. Otherwise its style says it.
    bb_width: Option<Length>,
    bb_height: Option<Length>,
    color: Option<Rgba>,
    #[serde(flatten)]
    view_box: ViewBox,
}

impl View for Svg {
    fn draw(&self, nested: &[Nested], size: Size) -> Scene {
        let mut drawing = Drawing {
            scene: Scene::new(),
            bounds: size.to_rect(),
        };
        drawing.svg(self, nested, size, Affine::IDENTITY, &Style::default());
        drawing.scene
    }
}

struct Drawing {
    scene: Scene,
    /// All that can be seen.
    bounds: Rect,
}

/// Where an element is.
#[derive(Clone, Copy)]
struct Place {
    /// From its own coordinates to those of the view.
    transform: Affine,
    /// The size of the view box, which percentages are relative to.
    viewport: Size,
}

impl Drawing {
    fn svg(&mut self, svg: &Svg, nested: &[Nested], size: Size, transform: Affine, style: &Style) {
        let Some((inside, viewport)) = svg.view_box.place(size) else {
            return;
        };
        let place = Place {
            transform: transform * inside,
            viewport,
        };
        let mut style = style.clone();
        if let Some(Rgba(color)) = svg.color {
            style.color = color;
        }
        self.all(nested, place, &style);
    }

    fn all(&mut self, elements: &[Nested], place: Place, style: &Style) {
        for element in elements {
            if let Some(node) = element.get::<Node>() {
                self.node(node, &element.nested, place, style);
            } else if let Some(svg) = element.get::<Svg>() {
                let length = |length: Option<Length>, reference| {
                    let length = length.unwrap_or(Length::FULL);
                    length.resolve(place.viewport, reference)
                };
                let size = Size::new(
                    length(svg.bb_width, Reference::Width),
                    length(svg.bb_height, Reference::Height),
                );
                self.scene
                    .push_clip_layer(Fill::NonZero, place.transform, &size.to_rect());
                self.svg(svg, &element.nested, size, place.transform, style);
                self.scene.pop_layer();
            }
        }
    }

    fn node(&mut self, node: &Node, nested: &[Nested], mut place: Place, style: &Style) {
        let attributes = &node.attributes;
        if attributes.is_hidden || attributes.opacity <= 0.0 {
            return;
        }
        place.transform *= attributes.transform;
        let style = style.inside(attributes);

        let is_faded = attributes.opacity < 1.0;
        if is_faded {
            self.scene.push_layer(
                Fill::NonZero,
                Mix::Normal,
                attributes.opacity,
                Affine::IDENTITY,
                &self.bounds,
                None,
                None,
            );
        }
        match &node.kind {
            Kind::Group => self.all(nested, place, &style),
            Kind::Definitions => {}
            Kind::Shape(shape) => {
                let outline = shape.outline(place.viewport);
                self.shape(&outline, place, &style, attributes.keeps_stroke_width);
            }
        }
        if is_faded {
            self.scene.pop_layer();
        }
    }

    fn shape(&mut self, outline: &BezPath, place: Place, style: &Style, keeps_stroke_width: bool) {
        if outline.is_empty() {
            return;
        }
        let Place {
            transform,
            viewport,
        } = place;
        if let Some(color) = style.fill() {
            self.scene.fill(
                style.fill_rule,
                transform,
                color,
                None,
                outline,
                AntiAliasing::Enabled,
            );
        }
        if let Some(color) = style.stroke() {
            let line = style.line(viewport);
            if keeps_stroke_width {
                let outline = transform * outline;
                self.scene.stroke(
                    &line,
                    Affine::IDENTITY,
                    color,
                    None,
                    &outline,
                    AntiAliasing::Enabled,
                );
            } else {
                self.scene.stroke(
                    &line,
                    transform,
                    color,
                    None,
                    outline,
                    AntiAliasing::Enabled,
                );
            }
        }
    }
}
