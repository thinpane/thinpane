//! Draws the views.

use std::sync::Arc;

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, Rect, Size, Vec2};
use peniko::{BlendMode, Compose, Fill, Mix};

use super::{Extent, View, ViewTree, grow, linear, placement, size};
use crate::{boxes, filter};

impl ViewTree {
    /// Draws the views, from back to front. `size` is the window's in logical
    /// pixels, and `transform` turns those into physical pixels.
    pub fn draw(&self, scene: &mut impl PaintScene, size: Size, transform: Affine) {
        let window = transform.transform_rect_bbox(size.to_rect());
        self.draw_children(&self.views[&self.root], scene, window, transform);
        for modal in &self.modals {
            let (moved, opacity) = modal.look(size);
            if opacity <= 0.0 {
                continue;
            }
            if opacity < 1.0 {
                push_see_through(scene, window, opacity);
            }
            self.draw_view(modal.tag, scene, window, transform * moved);
            if opacity < 1.0 {
                scene.pop_layer();
            }
        }
    }

    /// `visible` is the part of the window that isn't cut off, in physical
    /// pixels.
    fn draw_children(
        &self,
        parent: &View,
        scene: &mut impl PaintScene,
        visible: Rect,
        transform: Affine,
    ) {
        let transform = scrolled(transform, parent.scroll);
        // With room for the smooth edges of shapes.
        let is_visible = |extent: &Extent| {
            let drawn = extent.drawn.inflate(1.0, 1.0);
            transform.transform_rect_bbox(drawn).overlaps(visible)
        };
        for (tag, _) in self.children(parent, is_visible) {
            self.draw_view(tag, scene, visible, transform);
        }
    }

    /// `transform` is that of the content it's in.
    fn draw_view(&self, tag: i32, scene: &mut impl PaintScene, visible: Rect, transform: Affine) {
        let (view, data) = self.mounted(tag);
        if data.hidden || data.opacity <= 0.0 {
            return;
        }
        let transform = transform * placement(data);
        let Some((filter, area)) = filter::backdrop(data) else {
            self.draw_view_itself(tag, scene, visible, transform, data.opacity);
            return;
        };
        let is_faded = data.opacity < 1.0;
        let area = transform.transform_rect_bbox(area);
        let seen = area.intersect(visible);
        let all = if is_faded {
            let drawn = grow(self.extent(view, data).drawn, filter::reach(data));
            area.union(transform.transform_rect_bbox(drawn.inflate(1.0, 1.0)))
        } else {
            area
        };
        let all = all.intersect(visible);
        if all.is_zero_area() {
            return;
        }
        // Filters repeat the last pixels of the layer they're in for what's past its edge. In
        // the window's own, that would be the shadow around the app.
        let has_layer = is_faded || seen != area;
        if has_layer {
            push_see_through(scene, all, data.opacity);
        }
        scene.push_layer(
            Fill::NonZero,
            BlendMode::default(),
            1.0,
            transform,
            &boxes::frame(data),
            None,
            Some(Arc::new(filter)),
        );
        scene.pop_layer();
        if has_layer && !is_faded {
            scene.pop_layer();
        }
        self.draw_view_itself(tag, scene, visible, transform, 1.0);
        if is_faded {
            scene.pop_layer();
        }
    }

    /// Draws a view without what it does to what's behind it. `transform` is its own.
    fn draw_view_itself(
        &self,
        tag: i32,
        scene: &mut impl PaintScene,
        visible: Rect,
        transform: Affine,
        opacity: f32,
    ) {
        let (view, data) = self.mounted(tag);
        // The view and its children fade and mix as one, wherever they overlap.
        let blend = blend(data.blend_mode);
        let is_group = opacity < 1.0
            || blend != BlendMode::default()
            || data.isolated
            || !data.filters.is_empty();
        let mut visible = visible;
        if is_group {
            let bounds = self.extent(view, data).drawn.inflate(1.0, 1.0);
            let reach = filter::reach(data);
            let bounds_after = grow(bounds, reach);
            let area = transform.transform_rect_bbox(bounds_after);
            let area = area.intersect(visible);
            if area.is_zero_area() {
                return;
            }
            let filter = filter::filter(data, bounds);
            // Filters are in the view's coordinates.
            let (layer_transform, clip) = if filter.is_some() {
                (transform, bounds_after)
            } else {
                (Affine::IDENTITY, area.expand())
            };
            // What's out of view can still be seen as a shadow or blurred.
            let seen_from = Rect::new(-reach.x1, -reach.y1, -reach.x0, -reach.y0);
            visible = grow(visible, linear(transform).transform_rect_bbox(seen_from));
            scene.push_layer(
                Fill::NonZero,
                blend,
                opacity,
                layer_transform,
                &clip,
                filter.map(Arc::new),
                None,
            );
        }
        let is_visible = |area: Rect| transform.transform_rect_bbox(area).overlaps(visible);
        if is_visible(boxes::bounds(data)) {
            boxes::draw(data, scene, transform);
        }
        let has_content = view.text.is_some()
            || view.image.is_some()
            || view.input.is_some()
            || view.custom.is_some()
            || !view.children.is_empty();
        let clips = data.clips && has_content;
        let inside = boxes::inside(data);
        if !clips || is_visible(inside.rect) {
            let visible = if clips {
                scene.push_clip_layer(Fill::NonZero, transform, &inside);
                visible.intersect(transform.transform_rect_bbox(inside.rect))
            } else {
                visible
            };
            if let Some(image) = &view.image
                && is_visible(image.bounds())
            {
                image.draw(scene, transform, self.scale, &self.frames);
            }
            if let Some((area, color)) = self.line_break_highlight(tag) {
                scene.fill(
                    Fill::NonZero,
                    transform,
                    color,
                    None,
                    &area,
                    AntiAliasing::Enabled,
                );
            }
            if let Some(text) = &view.text
                && is_visible(text.bounds())
            {
                let highlight = self.highlight(tag, text);
                let transform = transform * Affine::translate(text.origin);
                text.layout.draw(scene, transform, highlight.as_ref());
            }
            if let Some(field) = &view.input
                && is_visible(inside.rect)
            {
                field.draw(scene, transform, inside.rect, self.shows_cursor);
            }
            if let Some(custom) = &view.custom
                && is_visible(size(data).to_rect())
            {
                self.draw_custom(tag, custom, scene, size(data), transform);
            }
            self.draw_children(view, scene, visible, transform);
            self.draw_scrollbars(tag, scene, transform);
            if clips {
                scene.pop_layer();
            }
        }
        if self.focus.is_shown && self.focus.view == Some(tag) {
            boxes::draw_focus(data, scene, transform);
        }
        if is_group {
            scene.pop_layer();
        }
    }
}

/// Starts a layer that fades. It has what's behind it too, for views that change that, and
/// looks the same as without if there are none. `area` is in physical pixels.
fn push_see_through(scene: &mut impl PaintScene, area: Rect, opacity: f32) {
    let area = area.expand();
    scene.push_layer(
        Fill::NonZero,
        BlendMode::default(),
        opacity,
        Affine::IDENTITY,
        &area,
        None,
        Some(Arc::new(filter::unchanged(area))),
    );
}

/// Moves by whole physical pixels, so that what's scrolled stays sharp.
fn scrolled(transform: Affine, scroll: Vec2) -> Affine {
    let offset = linear(transform) * scroll.to_point();
    Affine::translate(-offset.round().to_vec2()) * transform
}

fn blend(mode: thinpane_runtime::BlendMode) -> BlendMode {
    use thinpane_runtime::BlendMode as Mode;
    let mix = match mode {
        Mode::PlusLighter => return Compose::PlusLighter.into(),
        Mode::Multiply => Mix::Multiply,
        Mode::Screen => Mix::Screen,
        Mode::Overlay => Mix::Overlay,
        Mode::Darken => Mix::Darken,
        Mode::Lighten => Mix::Lighten,
        Mode::ColorDodge => Mix::ColorDodge,
        Mode::ColorBurn => Mix::ColorBurn,
        Mode::HardLight => Mix::HardLight,
        Mode::SoftLight => Mix::SoftLight,
        Mode::Difference => Mix::Difference,
        Mode::Exclusion => Mix::Exclusion,
        Mode::Hue => Mix::Hue,
        Mode::Saturation => Mix::Saturation,
        Mode::Color => Mix::Color,
        Mode::Luminosity => Mix::Luminosity,
        _ => Mix::Normal,
    };
    mix.into()
}

#[cfg(test)]
mod tests {
    use anyrender::recording::RenderCommand;
    use thinpane_runtime::{BoxShadow, Filter, FilterKind, Offset, ROOT_TAG};

    use super::{
        super::tests::{self, data, drawn, family, insert, nested_scroll_views, view},
        *,
    };
    use kurbo::Point;

    #[test]
    fn draws_from_back_to_front() {
        let positions: Vec<_> = drawn(&family())
            .iter()
            .map(|command| match command {
                RenderCommand::Fill(fill) => fill.transform.translation(),
                command => panic!("expected a background, got {command:?}"),
            })
            .collect();
        // In physical pixels.
        assert_eq!(
            positions,
            [
                Vec2::new(20.0, 0.0),
                Vec2::new(20.0, 0.0),
                Vec2::new(60.0, 20.0)
            ]
        );
    }

    #[test]
    fn fades_children_with_their_parent() {
        let mut tree = family();
        data(&mut tree, 2).opacity = 0.5;
        let commands = drawn(&tree);
        assert!(matches!(&commands[0], RenderCommand::PushLayer(layer) if layer.alpha == 0.5));
        assert!(matches!(commands.last(), Some(RenderCommand::PopLayer)));
        assert_eq!(commands.len(), 5);

        data(&mut tree, 2).opacity = 0.0;
        assert!(drawn(&tree).is_empty());
    }

    #[test]
    fn draws_what_is_seen_through_filters() {
        let mut tree = ViewTree::new(ROOT_TAG);
        insert(&mut tree, 2, ROOT_TAG, 0, view(-60.0, 0.0, 50.0, 50.0));
        assert_eq!(drawn(&tree).len(), 0);
        data(&mut tree, 2).filters = vec![Filter {
            kind: FilterKind::DropShadow,
            amount: 0.0,
            offset: Offset { x: 60.0, y: 0.0 },
            color: 0xff00_0000,
        }];
        // In a layer.
        assert_eq!(drawn(&tree).len(), 3);
    }

    #[test]
    fn filters_what_is_behind() {
        let mut tree = ViewTree::new(ROOT_TAG);
        insert(&mut tree, 2, ROOT_TAG, 0, view(40.0, 40.0, 20.0, 20.0));
        data(&mut tree, 2).backdrop_filters = vec![Filter {
            kind: FilterKind::Blur,
            amount: 2.0,
            offset: Offset { x: 0.0, y: 0.0 },
            color: 0,
        }];
        // A layer without anything in it, and the background.
        assert_eq!(drawn(&tree).len(), 3);
        // At the edge of the window, in a copy of what's there.
        data(&mut tree, 2).frame.x = 0.0;
        assert_eq!(drawn(&tree).len(), 5);
        // Fades together with the background.
        data(&mut tree, 2).opacity = 0.5;
        let commands = drawn(&tree);
        assert_eq!(commands.len(), 5);
        assert!(matches!(&commands[0], RenderCommand::PushLayer(layer) if layer.alpha == 0.5));
        assert!(matches!(&commands[3], RenderCommand::Fill(_)));
        // Out of view.
        data(&mut tree, 2).frame.x = -60.0;
        assert!(drawn(&tree).is_empty());
    }

    #[test]
    fn draws_only_what_is_visible() {
        let mut tree = nested_scroll_views();
        // Two backgrounds and two clips. The last view is below.
        assert_eq!(drawn(&tree).len(), 6);
        // A shadow reaches into view before the view itself does.
        data(&mut tree, 6).shadows = vec![BoxShadow {
            x: 0.0,
            y: 0.0,
            blur: 10.0,
            spread: 10.0,
            color: 0xff00_0000,
            inset: false,
        }];
        assert_eq!(drawn(&tree).len(), 8);
        data(&mut tree, 6).shadows.clear();
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 20.4), None);
        let drawn = drawn(&tree);
        let RenderCommand::Fill(last) = &drawn[4] else {
            panic!("expected a background, got {:?}", drawn[4]);
        };
        // At a scale of 2, on a whole pixel.
        assert_eq!(last.transform.translation(), Vec2::new(0.0, 199.0));

        // Faded views aren't given a layer either.
        let mut tree = nested_scroll_views();
        data(&mut tree, 6).opacity = 0.5;
        assert_eq!(tests::drawn(&tree).len(), 6);
    }
}
