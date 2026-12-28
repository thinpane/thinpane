//! Draws elements.

use components::{
    Nested, View,
    anyrender::{AntiAliasing, Paint, PaintScene, Scene},
    kurbo::{Affine, BezPath, Shape as _, Size, Stroke},
    peniko::{Fill, Mix},
};

use crate::{
    Kind, Node, Svg,
    clip::Clip,
    document::{Document, Place},
    style::Style,
};

impl View for Svg {
    fn draw(&self, nested: &[Nested], size: Size) -> Scene {
        let mut scene = Scene::new();
        let Some((transform, viewport)) = self.view_box.place(size) else {
            return scene;
        };
        let place = Place {
            transform,
            viewport,
            visible: size.to_rect(),
        };
        let document = Document::new(nested, self.style(&Style::default()));
        document.draw_all(&mut scene, nested, place, &document.style);
        scene
    }
}

impl<'a> Document<'a> {
    pub fn draw_all(
        &self,
        scene: &mut Scene,
        elements: &'a [Nested],
        place: Place,
        style: &Style<'a>,
    ) {
        for element in elements {
            if let Some(node) = element.get::<Node>() {
                self.draw(scene, node, &element.nested, place, style);
            } else if let Some(svg) = element.get::<Svg>()
                && let Some(contents) = Self::svg(svg, &element.nested, place)
            {
                let style = svg.style(style);
                if let Some(clip) = contents.clip {
                    scene.push_clip_layer(Fill::NonZero, place.transform, &clip);
                }
                self.draw_all(scene, contents.elements, contents.place, &style);
                if contents.clip.is_some() {
                    scene.pop_layer();
                }
            }
        }
    }

    fn draw(
        &self,
        scene: &mut Scene,
        node: &'a Node,
        nested: &'a [Nested],
        mut place: Place,
        style: &Style<'a>,
    ) {
        let attributes = &node.attributes;
        if attributes.is_hidden || !node.kind.is_visible() {
            return;
        }
        let opacity = if style.is_silhouette() {
            1.0
        } else {
            attributes.opacity
        };
        if opacity <= 0.0 {
            return;
        }
        place.transform *= attributes.transform;
        let style = style.inside(attributes);

        let clip = self.clip(node, place, &style);
        if let Clip::Everything = clip {
            return;
        }
        let mask = attributes.mask.as_deref();
        let mask = mask.filter(|_| !style.is_silhouette()).and_then(|name| {
            let (mask, contents, following) = self.follow_node(name)?;
            matches!(mask.kind, Kind::Mask(_)).then_some((mask, contents, following))
        });

        if let Clip::Path(rule, path) = &clip {
            scene.push_clip_layer(*rule, Affine::IDENTITY, path);
        }
        // Masks need what they apply to on its own.
        let is_layer = opacity < 1.0 || mask.is_some() || matches!(clip, Clip::Shapes(..));
        if is_layer {
            let visible = &place.visible;
            let clip = Fill::NonZero;
            scene.push_layer(
                clip,
                Mix::Normal,
                opacity,
                Affine::IDENTITY,
                visible,
                None,
                None,
            );
        }
        self.draw_contents(scene, node, nested, place, &style);
        if let Clip::Shapes(clip, shapes, _following) = &clip {
            self.apply_clip(scene, clip, shapes, place, &style);
        }
        if let Some((mask, contents, _following)) = mask {
            let bounds = self.bounds(node, nested, place);
            self.apply_mask(scene, mask, contents, bounds, place);
        }
        if is_layer {
            scene.pop_layer();
        }
        if let Clip::Path(..) = clip {
            scene.pop_layer();
        }
    }

    fn draw_contents(
        &self,
        scene: &mut Scene,
        node: &'a Node,
        nested: &'a [Nested],
        place: Place,
        style: &Style<'a>,
    ) {
        if let Kind::Shape(shape) = &node.kind {
            let outline = shape.outline(place.viewport);
            if outline.is_empty() {
                return;
            }
            self.draw_shape(
                scene,
                &outline,
                place,
                style,
                node.attributes.keeps_stroke_width,
            );
            if shape.has_corners() {
                self.draw_markers(scene, &outline, place, style);
            }
            return;
        }
        let used = matches!(node.kind, Kind::Use(_));
        let style = if used {
            style.clone().with_context(style)
        } else {
            style.clone()
        };
        self.enter(node, nested, place, |contents| {
            if let Some(clip) = contents.clip {
                scene.push_clip_layer(Fill::NonZero, place.transform, &clip);
            }
            self.draw_all(scene, contents.elements, contents.place, &style);
            if contents.clip.is_some() {
                scene.pop_layer();
            }
        });
    }

    fn draw_shape(
        &self,
        scene: &mut Scene,
        outline: &BezPath,
        place: Place,
        style: &Style<'a>,
        keeps_stroke_width: bool,
    ) {
        let transform = place.transform;
        let paint = |brush| self.paint(brush, style.color, Some(outline.bounding_box()), place);
        if let Some((paint, inside)) = style.fill().and_then(paint) {
            scene.fill(
                style.fill_rule(),
                transform,
                &paint,
                Some(inside),
                outline,
                AntiAliasing::Enabled,
            );
        }
        if let Some((paint, inside)) = style.stroke().and_then(paint) {
            let mut stroke =
                |line: &Stroke, transform, paint: &Paint, inside, outline: &BezPath| {
                    scene.stroke(
                        line,
                        transform,
                        paint,
                        Some(inside),
                        outline,
                        AntiAliasing::Enabled,
                    );
                };
            let line = style.line(place.viewport);
            if keeps_stroke_width {
                let outline = transform * outline;
                stroke(
                    &line,
                    Affine::IDENTITY,
                    &paint,
                    transform * inside,
                    &outline,
                );
            } else {
                stroke(&line, transform, &paint, inside, outline);
            }
        }
    }
}
