//! Images in a drawing.

use serde::Deserialize;
use thinpane_native::{
    ImageSource, Nested,
    anyrender::{AntiAliasing, Paint, PaintScene, Scene},
    kurbo::{Affine, Rect, Size, Vec2},
    peniko::{Fill, ImageBrushRef, ImageSampler},
};

use crate::{
    document::{Document, Place},
    length::{Length, Reference},
    view_box::ViewBox,
};

#[derive(Deserialize)]
pub struct Image {
    #[serde(default)]
    x: Length,
    #[serde(default)]
    y: Length,
    #[serde(default)]
    width: Length,
    #[serde(default)]
    height: Length,
    src: Option<ImageSource>,
    /// Only how it fits.
    #[serde(flatten)]
    view_box: ViewBox,
}

impl Image {
    /// Where it is. Without a size, that's only known once it's loaded.
    pub fn area(&self, place: Place) -> Rect {
        Rect::from_origin_size(
            (
                place.resolve(self.x, Reference::Width),
                place.resolve(self.y, Reference::Height),
            ),
            (
                place.resolve(self.width, Reference::Width),
                place.resolve(self.height, Reference::Height),
            ),
        )
    }
}

impl Document<'_> {
    pub fn draw_image(&self, scene: &mut Scene, element: &Nested, image: &Image, place: Place) {
        let Some(source) = image.src.as_ref().filter(|source| !source.uri.is_empty()) else {
            return;
        };
        let mut area = image.area(place);
        let [a, b, c, d, _, _] = place.transform.as_coeffs();
        let shown = Size::new(area.width() * a.hypot(b), area.height() * c.hypot(d));
        let Some(image_data) = self.context.image(element, source, shown) else {
            return;
        };
        if area.width() == 0.0 {
            area.x1 = area.x0 + image_data.size.width;
        }
        if area.height() == 0.0 {
            area.y1 = area.y0 + image_data.size.height;
        }
        let Some(fit) = image.view_box.fit(image_data.size, area.size()) else {
            return;
        };
        let fit = Affine::translate(area.origin().to_vec2()) * fit;
        let whole = fit.transform_rect_bbox(image_data.size.to_rect());
        let pixels = &image_data.pixels;
        let scale = Vec2::new(
            image_data.size.width / f64::from(pixels.width),
            image_data.size.height / f64::from(pixels.height),
        );
        let paint = Paint::Image(ImageBrushRef {
            image: pixels,
            sampler: ImageSampler::default(),
        });
        scene.fill(
            Fill::NonZero,
            place.transform,
            paint,
            Some(fit * Affine::scale_non_uniform(scale.x, scale.y)),
            &whole.intersect(area),
            AntiAliasing::Enabled,
        );
    }
}
