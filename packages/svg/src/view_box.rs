//! How a drawing's own coordinates fit into the space it has.

use serde::Deserialize;
use thinpane_native::kurbo::{Affine, Rect, Size, Vec2};

#[derive(Deserialize)]
#[serde(from = "Properties")]
pub struct ViewBox {
    /// Without one, coordinates are pixels.
    area: Option<Rect>,
    fit: Fit,
}

enum Fit {
    Stretch,
    /// Keeps its proportions. The alignment goes from 0 to 1 on both axes.
    Scale {
        align: Vec2,
        /// All of the space instead of all of the drawing.
        covers: bool,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Properties {
    min_x: Option<f64>,
    min_y: Option<f64>,
    vb_width: Option<f64>,
    vb_height: Option<f64>,
    align: Option<String>,
    meet_or_slice: Option<f64>,
}

const SLICE: f64 = 1.0;
const NONE: f64 = 2.0;

impl From<Properties> for ViewBox {
    fn from(properties: Properties) -> Self {
        let area = (|| {
            let origin = (properties.min_x?, properties.min_y?);
            let size = (properties.vb_width?, properties.vb_height?);
            Some(Rect::from_origin_size(origin, size))
        })();
        let align = properties.align.as_deref().unwrap_or("xMidYMid");
        let part = |min, mid| match align {
            _ if align.contains(min) => 0.0,
            _ if align.contains(mid) => 0.5,
            _ => 1.0,
        };
        let fit = if align == "none" || properties.meet_or_slice == Some(NONE) {
            Fit::Stretch
        } else {
            Fit::Scale {
                align: Vec2::new(part("xMin", "xMid"), part("YMin", "YMid")),
                covers: properties.meet_or_slice == Some(SLICE),
            }
        };
        Self { area, fit }
    }
}

impl ViewBox {
    pub fn has_area(&self) -> bool {
        self.area.is_some()
    }

    /// Turns its coordinates into those of a space of this size, and says how large that is in
    /// them. None if nothing can be seen.
    pub fn place(&self, space: Size) -> Option<(Affine, Size)> {
        let Some(area) = self.area else {
            return (!space.is_zero_area()).then_some((Affine::IDENTITY, space));
        };
        let fit = self.fit(area.size(), space)?;
        let to_origin = Affine::translate(-area.origin().to_vec2());
        Some((fit * to_origin, area.size()))
    }

    /// Puts something of a size into a space, whatever the view box is.
    pub fn fit(&self, size: Size, space: Size) -> Option<Affine> {
        let is_empty = |size: Size| size.width <= 0.0 || size.height <= 0.0;
        if is_empty(space) || is_empty(size) {
            return None;
        }
        let mut scale = Vec2::new(space.width / size.width, space.height / size.height);
        let mut offset = Vec2::ZERO;
        if let Fit::Scale { align, covers } = self.fit {
            let both = if covers {
                scale.x.max(scale.y)
            } else {
                scale.x.min(scale.y)
            };
            scale = Vec2::new(both, both);
            let left = space.to_vec2() - size.to_vec2() * both;
            offset = Vec2::new(left.x * align.x, left.y * align.y);
        }
        Some(Affine::translate(offset) * Affine::scale_non_uniform(scale.x, scale.y))
    }
}

#[cfg(test)]
mod tests {
    use thinpane_native::kurbo::Point;

    use super::*;

    fn place(align: Option<&str>, meet_or_slice: f64) -> Rect {
        let view_box = ViewBox::from(Properties {
            min_x: Some(10.0),
            min_y: Some(20.0),
            vb_width: Some(50.0),
            vb_height: Some(50.0),
            align: align.map(str::to_owned),
            meet_or_slice: Some(meet_or_slice),
        });
        let (transform, size) = view_box.place(Size::new(200.0, 100.0)).unwrap();
        assert_eq!(size, Size::new(50.0, 50.0));
        Rect::from_points(
            transform * Point::new(10.0, 20.0),
            transform * Point::new(60.0, 70.0),
        )
    }

    #[test]
    fn fits_into_a_space() {
        assert_eq!(place(None, 0.0), Rect::new(50.0, 0.0, 150.0, 100.0));
        assert_eq!(
            place(Some("xMinYMax"), 0.0),
            Rect::new(0.0, 0.0, 100.0, 100.0)
        );
        assert_eq!(
            place(Some("xMinYMax"), SLICE),
            Rect::new(0.0, -100.0, 200.0, 100.0)
        );
        assert_eq!(
            place(Some("xMaxYMin"), SLICE),
            Rect::new(0.0, 0.0, 200.0, 200.0)
        );
        assert_eq!(place(Some("none"), 0.0), Rect::new(0.0, 0.0, 200.0, 100.0));
    }
}
