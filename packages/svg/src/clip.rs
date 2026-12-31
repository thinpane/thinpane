//! Clip paths and masks.

use serde::Deserialize;
use thinpane_native::{
    Nested,
    anyrender::{MaskMode, PaintScene, Scene},
    kurbo::{Affine, BezPath, Rect},
    peniko::Fill,
};

use crate::{
    Kind, Node,
    document::{Document, Following, Place},
    length::{Length, Reference},
    paint::Units,
    style::Style,
};

/// What's cut off an element.
pub enum Clip<'d, 'a> {
    Nothing,
    Everything,
    /// All that's outside of a path, in the coordinates of what it's drawn in.
    Path(Fill, BezPath),
    /// All that's outside of some shapes.
    Shapes(&'a Node, &'a [Nested], Following<'d, 'a>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mask {
    x: Length,
    y: Length,
    width: Length,
    height: Length,
    mask_units: Units,
    mask_content_units: Units,
    /// Otherwise it's how bright it is that counts.
    #[serde(rename = "maskType")]
    mode: f64,
}

const ALPHA: f64 = 1.0;

impl<'a> Document<'a> {
    pub fn clip(&self, node: &'a Node, place: Place, style: &Style<'a>) -> Clip<'_, 'a> {
        let name = node.attributes.clip_path.as_deref();
        let Some((clip, shapes, following)) = name.and_then(|name| self.follow_node(name)) else {
            return Clip::Nothing;
        };
        if !matches!(clip.kind, Kind::ClipPath) {
            return Clip::Nothing;
        }
        match shapes {
            [] => Clip::Everything,
            // Most are like this, and need no layer.
            [shape] if let Some((rule, path)) = self.simple_clip(clip, shape, place, style) => {
                Clip::Path(rule, path)
            }
            _ => Clip::Shapes(clip, shapes, following),
        }
    }

    /// One that's a single path, if it is.
    fn simple_clip(
        &self,
        clip: &'a Node,
        shape: &'a Nested,
        place: Place,
        style: &Style<'a>,
    ) -> Option<(Fill, BezPath)> {
        let node = shape.get::<Node>()?;
        let Kind::Shape(shape) = &node.kind else {
            return None;
        };
        let is_clipped = [clip, node]
            .iter()
            .any(|node| node.attributes.clip_path.is_some());
        if is_clipped || node.attributes.is_hidden {
            return None;
        }
        let style = style.silhouette();
        let style = style.inside(&clip.attributes).inside(&node.attributes);
        let transform = place.transform * clip.attributes.transform * node.attributes.transform;
        let outline = shape.outline(place.viewport);
        Some((style.fill_rule(), transform * &*outline))
    }

    /// Cuts what was drawn in a layer.
    pub fn apply_clip(
        &self,
        scene: &mut Scene,
        clip: &'a Node,
        shapes: &'a [Nested],
        mut place: Place,
        style: &Style<'a>,
    ) {
        let visible = &place.visible;
        scene.push_mask_layer(Fill::NonZero, MaskMode::Alpha, Affine::IDENTITY, visible);
        place.transform *= clip.attributes.transform;
        let style = style.silhouette().inside(&clip.attributes);
        // It can have one of its own.
        match self.clip(clip, place, &style) {
            Clip::Everything => {}
            Clip::Nothing => self.draw_all(scene, shapes, place, &style),
            Clip::Path(rule, path) => {
                scene.push_clip_layer(rule, Affine::IDENTITY, &path);
                self.draw_all(scene, shapes, place, &style);
                scene.pop_layer();
            }
            Clip::Shapes(clip, others, _following) => {
                self.draw_all(scene, shapes, place, &style);
                self.apply_clip(scene, clip, others, place, &style);
            }
        }
        scene.pop_layer();
    }

    /// Masks what was drawn in a layer, which has these bounds.
    pub fn apply_mask(
        &self,
        scene: &mut Scene,
        node: &'a Node,
        contents: &'a [Nested],
        bounds: Option<Rect>,
        place: Place,
    ) {
        let Kind::Mask(mask) = &node.kind else {
            return;
        };
        let mode = if mask.mode == ALPHA {
            MaskMode::Alpha
        } else {
            MaskMode::Luminance
        };
        // Without an area, nothing is left.
        let area = mask.mask_units.place(bounds, place.viewport);
        let area = area.map_or(Rect::ZERO, |(units, whole)| {
            units.transform_rect_bbox(Rect::from_origin_size(
                (
                    mask.x.resolve(whole, Reference::Width),
                    mask.y.resolve(whole, Reference::Height),
                ),
                (
                    mask.width.resolve(whole, Reference::Width),
                    mask.height.resolve(whole, Reference::Height),
                ),
            ))
        });
        let visible = &place.visible;
        scene.push_mask_layer(Fill::NonZero, mode, Affine::IDENTITY, visible);
        // Not the layer's own clip, as that leaves a line where it ends between two pixels.
        scene.push_clip_layer(Fill::NonZero, place.transform, &area);
        if let Some((units, viewport)) = mask.mask_content_units.place(bounds, place.viewport) {
            let place = Place {
                transform: place.transform * node.attributes.transform * units,
                viewport,
                ..place
            };
            let style = self.style.inside(&node.attributes);
            self.draw_all(scene, contents, place, &style);
        }
        scene.pop_layer();
        scene.pop_layer();
    }
}
