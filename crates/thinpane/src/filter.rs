//! Changes what a view looks like as a whole, or what's behind it.

use anyrender::filters::{Filter, FilterEffect};
use kurbo::Rect;
use thinpane_runtime::{FilterKind, ViewData};

use crate::{boxes, tree::size};

/// What to do to a view that covers `bounds`, if anything.
pub fn filter(data: &ViewData, bounds: Rect) -> Option<Filter> {
    (!data.filters.is_empty()).then(|| Filter::linear_list(effects(&data.filters), bounds))
}

/// What to do to what's behind a view, if anything, and the area that this looks at.
pub fn backdrop(data: &ViewData) -> Option<(Filter, Rect)> {
    if data.backdrop_filters.is_empty() {
        return None;
    }
    let effects: Vec<_> = effects(&data.backdrop_filters).collect();
    let frame = size(data).to_rect();
    let area = Filter::region_for_bounds(frame, &effects);
    Some((Filter::linear_list(effects, frame), area))
}

/// Shows an area as it is.
pub fn unchanged(area: Rect) -> Filter {
    Filter::single(FilterEffect::opacity(1.0), area)
}

/// How far from a point that point can be seen, on each side.
pub fn reach(data: &ViewData) -> Rect {
    let effects: Vec<_> = effects(&data.filters).collect();
    Filter::region_for_bounds(Rect::ZERO, &effects)
}

fn effects(filters: &[thinpane_runtime::Filter]) -> impl Iterator<Item = FilterEffect> {
    filters.iter().filter_map(|filter| {
        let amount = filter.amount;
        // More than all of it is the same as all of it.
        let part = amount.min(1.0);
        Some(match filter.kind {
            FilterKind::Blur => FilterEffect::blur(amount),
            FilterKind::Brightness => FilterEffect::brightness(amount),
            FilterKind::Contrast => FilterEffect::contrast(amount),
            FilterKind::DropShadow => FilterEffect::drop_shadow(
                filter.offset.x,
                filter.offset.y,
                amount,
                boxes::visible(filter.color)?,
            ),
            FilterKind::Grayscale => FilterEffect::grayscale(part),
            FilterKind::HueRotate => FilterEffect::hue_rotate(amount.to_radians()),
            FilterKind::Invert => FilterEffect::invert(part),
            FilterKind::Opacity => FilterEffect::opacity(part),
            FilterKind::Saturate => FilterEffect::saturate(amount),
            FilterKind::Sepia => FilterEffect::sepia(part),
            _ => unreachable!("C++ only sends these"),
        })
    })
}
