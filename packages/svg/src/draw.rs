//! Draws elements.

use thinpane_native::{
    Context, Nested, View,
    anyrender::{AntiAliasing, Paint, PaintScene, Scene},
    kurbo::{Affine, BezPath, Point, Rect, Shape as _, Stroke},
    peniko::{Fill, Mix},
};

use crate::{
    Kind, Node, Svg,
    clip::Clip,
    document::{Document, Place},
    style::Style,
    text::PlacedText,
};

impl View for Svg {
    fn draw(&self, context: &Context) -> Scene {
        let mut scene = Scene::new();
        if let Some(place) = self.place(context) {
            let document = Document::new(context, self.style(&Style::default()));
            document.draw_all(&mut scene, context.nested, place, &document.style);
        }
        scene
    }

    fn find(&self, context: &Context, point: Point) -> Option<i32> {
        let document = Document::new(context, self.style(&Style::default()));
        document.find(context.nested, self.place(context)?, &document.style, point)
    }
}

/// What a shape or some letters are painted in.
struct Painted<'p> {
    outline: &'p BezPath,
    rule: Fill,
    /// What gradients and patterns can be relative to.
    bounds: Rect,
    keeps_stroke_width: bool,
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
                self.draw(scene, element, node, place, style);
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
        element: &'a Nested,
        node: &'a Node,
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
        self.draw_contents(scene, element, node, place, &style);
        if let Clip::Shapes(clip, shapes, _following) = &clip {
            self.apply_clip(scene, clip, shapes, place, &style);
        }
        if let Some((mask, contents, _following)) = mask {
            let bounds = self.bounds(node, &element.nested, place, &style, false);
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
        element: &'a Nested,
        node: &'a Node,
        place: Place,
        style: &Style<'a>,
    ) {
        match &node.kind {
            Kind::Shape(shape) => {
                let outline = shape.outline(place.viewport);
                if outline.is_empty() {
                    return;
                }
                let painted = Painted {
                    outline: &outline,
                    rule: style.fill_rule(),
                    bounds: outline.bounding_box(),
                    keeps_stroke_width: node.attributes.keeps_stroke_width,
                };
                self.draw_shape(scene, &painted, place, style);
                if shape.has_corners() {
                    self.draw_markers(scene, &outline, place, style);
                }
                return;
            }
            Kind::Image(image) => {
                if !style.is_silhouette() {
                    self.draw_image(scene, element, image, place);
                }
                return;
            }
            Kind::Text(_) => {
                if !style.is_in_text {
                    self.place_text(node, &element.nested, place, style);
                }
                if let Some(text) = self.placed_text(node) {
                    self.draw_letters(scene, node, &text, place, style);
                    return;
                }
            }
            _ => {}
        }
        let style = style.for_contents(node);
        self.enter(node, &element.nested, place, |contents| {
            if let Some(clip) = contents.clip {
                scene.push_clip_layer(Fill::NonZero, place.transform, &clip);
            }
            self.draw_all(scene, contents.elements, contents.place, &style);
            if contents.clip.is_some() {
                scene.pop_layer();
            }
        });
    }

    fn draw_letters(
        &self,
        scene: &mut Scene,
        node: &Node,
        text: &PlacedText,
        place: Place,
        style: &Style<'a>,
    ) {
        let Some(bounds) = text.bounds() else {
            return;
        };
        for outline in [&text.bars, &text.outline] {
            if outline.is_empty() {
                continue;
            }
            let painted = Painted {
                outline,
                // Letters are made for it.
                rule: Fill::NonZero,
                bounds,
                keeps_stroke_width: node.attributes.keeps_stroke_width,
            };
            self.draw_shape(scene, &painted, place, style);
        }
        if let Some((_, opacity)) = style.fill() {
            for (transform, picture) in &text.pictures {
                picture.draw(scene, opacity, place.transform * *transform);
            }
        }
    }

    fn draw_shape(&self, scene: &mut Scene, painted: &Painted, place: Place, style: &Style<'a>) {
        let Painted { outline, .. } = *painted;
        let transform = place.transform;
        let paint = |brush| self.paint(brush, style.color, Some(painted.bounds), place);
        if let Some((paint, inside)) = style.fill().and_then(paint) {
            scene.fill(
                painted.rule,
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
            if painted.keeps_stroke_width {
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
