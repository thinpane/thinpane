use std::{
    collections::{BTreeSet, HashMap},
    mem,
    sync::Arc,
};

use anyrender::PaintScene;
use kurbo::{Affine, Point, Rect, Shape, Size, Vec2};
use peniko::{BlendMode, Compose, Fill, Mix};
use runtime::{MountOperation, PointerEvents, ROOT_TAG, ViewData};
use text::TextLayout;

use crate::boxes;

/// What Fabric mounted, as needed to draw it and to find views under the pointer.
pub struct ViewTree {
    /// By tag. Always contains the root.
    views: HashMap<i32, View>,
    /// Which were scrolled since the app was told.
    scrolled: BTreeSet<i32>,
}

#[derive(Default)]
struct View {
    /// Set when it's inserted. The root may not have any, and doesn't need it.
    data: Option<ViewData>,
    text: Option<Text>,
    parent: Option<i32>,
    children: Vec<i32>,
    /// How far its content moved up and to the left.
    scroll: Vec2,
}

struct Text {
    origin: Vec2,
    layout: Arc<TextLayout>,
}

impl Text {
    /// Letters can reach out of their line, but not by a whole line.
    fn bounds(&self) -> Rect {
        let size = Size::new(self.layout.width().into(), self.layout.height().into());
        size.to_rect().inflate(size.height, size.height) + self.origin
    }
}

/// A view that can be touched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub tag: i32,
    /// From the window's coordinates to its own.
    pub from_window: Affine,
}

impl ViewTree {
    pub fn new() -> Self {
        Self {
            views: HashMap::from([(ROOT_TAG, View::default())]),
            scrolled: BTreeSet::new(),
        }
    }

    pub fn apply(&mut self, operation: MountOperation) {
        match operation {
            MountOperation::Create { tag } => {
                self.views.insert(tag, View::default());
            }
            MountOperation::Delete { tag } => {
                self.views.remove(&tag);
            }
            MountOperation::Insert {
                tag,
                parent,
                index,
                view,
            } => {
                self.view_mut(parent).children.insert(index, tag);
                self.view_mut(tag).parent = Some(parent);
                self.update(tag, view);
            }
            MountOperation::Remove { parent, index, .. } => {
                self.view_mut(parent).children.remove(index);
            }
            MountOperation::Update { tag, view } => self.update(tag, view),
            MountOperation::SetText { tag, x, y, layout } => {
                self.view_mut(tag).text = Some(Text {
                    origin: Vec2::new(x.into(), y.into()),
                    layout,
                });
            }
        }
    }

    fn update(&mut self, tag: i32, data: ViewData) {
        let view = self.view_mut(tag);
        // There may be less to scroll now.
        let scroll = within(view.scroll, &data);
        view.data = Some(data);
        self.scroll_to(tag, scroll);
    }

    fn scroll_to(&mut self, tag: i32, scroll: Vec2) {
        let view = self.view_mut(tag);
        if view.scroll != scroll {
            view.scroll = scroll;
            self.scrolled.insert(tag);
        }
    }

    /// Scrolls what's at a point in the window. What a view can't scroll any
    /// further, the one around it does. Returns whether anything moved.
    pub fn scroll(&mut self, point: Point, mut delta: Vec2) -> bool {
        let Some(target) = self.hit_test(point) else {
            return false;
        };
        let mut tag = target.tag;
        let mut from_window = linear(target.from_window);
        let mut moved = false;
        loop {
            let view = &self.views[&tag];
            let (Some(data), Some(parent)) = (&view.data, view.parent) else {
                return moved;
            };
            let from = view.scroll;
            let wanted = from + (from_window * delta.to_point()).to_vec2();
            let to = within(wanted, data);
            let to_parent = linear(placement(data));
            if to != from {
                self.scroll_to(tag, to);
                moved = true;
                delta = (from_window.inverse() * (wanted - to).to_point()).to_vec2();
            }
            from_window = to_parent * from_window;
            tag = parent;
        }
    }

    /// The views that were scrolled since the last call, and how far they are.
    pub fn take_scrolled(&mut self) -> Vec<(i32, Vec2)> {
        mem::take(&mut self.scrolled)
            .into_iter()
            .filter_map(|tag| Some((tag, self.views.get(&tag)?.scroll)))
            .collect()
    }

    fn view_mut(&mut self, tag: i32) -> &mut View {
        self.views
            .get_mut(&tag)
            .expect("Fabric creates views before it uses them")
    }

    /// Views in the tree, with their data.
    fn mounted(&self, tags: &[i32]) -> impl DoubleEndedIterator<Item = (i32, &View, &ViewData)> {
        tags.iter().map(|tag| {
            let view = &self.views[tag];
            let data = view.data.as_ref().expect("views have data once inserted");
            (*tag, view, data)
        })
    }

    /// Draws the views, from back to front. `size` is the window's in logical
    /// pixels, and `transform` turns those into physical pixels.
    pub fn draw(&self, scene: &mut impl PaintScene, size: Size, transform: Affine) {
        let window = transform.transform_rect_bbox(size.to_rect());
        self.draw_all(&self.views[&ROOT_TAG].children, scene, window, transform);
    }

    /// `visible` is the part of the window that isn't cut off, in physical
    /// pixels.
    fn draw_all(
        &self,
        tags: &[i32],
        scene: &mut impl PaintScene,
        visible: Rect,
        transform: Affine,
    ) {
        for (_, view, data) in self.mounted(tags) {
            if data.hidden || data.opacity <= 0.0 {
                continue;
            }
            let outer = transform;
            let transform = outer * placement(data);
            // The view and its children fade and mix as one, wherever they overlap.
            let blend = blend(data.blend_mode);
            let is_group = data.opacity < 1.0 || blend != BlendMode::default() || data.isolated;
            if is_group {
                let area = self.bounds(view, data, outer).intersect(visible);
                if area.is_zero_area() {
                    continue;
                }
                scene.push_layer(
                    Fill::NonZero,
                    blend,
                    data.opacity,
                    Affine::IDENTITY,
                    &area.expand(),
                    None,
                    None,
                );
            }
            let is_visible = |area: Rect| transform.transform_rect_bbox(area).overlaps(visible);
            if is_visible(boxes::bounds(data)) {
                boxes::draw(data, scene, transform);
            }
            let clips = data.clips && (view.text.is_some() || !view.children.is_empty());
            let inside = boxes::inside(data);
            if !clips || is_visible(inside.rect) {
                let visible = if clips {
                    scene.push_clip_layer(Fill::NonZero, transform, &inside);
                    visible.intersect(transform.transform_rect_bbox(inside.rect))
                } else {
                    visible
                };
                if let Some(text) = &view.text
                    && is_visible(text.bounds())
                {
                    text.layout
                        .draw(scene, transform * Affine::translate(text.origin));
                }
                self.draw_all(
                    &view.children,
                    scene,
                    visible,
                    scrolled(transform, view.scroll),
                );
                if clips {
                    scene.pop_layer();
                }
            }
            if is_group {
                scene.pop_layer();
            }
        }
    }

    /// Everything that drawing a view and its children can touch. `transform` is
    /// its parent's.
    fn bounds(&self, view: &View, data: &ViewData, transform: Affine) -> Rect {
        let transform = transform * placement(data);
        let mut bounds = transform.transform_rect_bbox(boxes::bounds(data));
        if data.clips {
            return bounds;
        }
        if let Some(text) = &view.text {
            bounds = bounds.union(transform.transform_rect_bbox(text.bounds()));
        }
        for (_, child, data) in self.mounted(&view.children) {
            bounds = bounds.union(self.bounds(child, data, transform));
        }
        bounds
    }

    /// The frontmost view that can be touched at a point in the window.
    pub fn hit_test(&self, point: Point) -> Option<Target> {
        self.hit_test_all(&self.views[&ROOT_TAG].children, point, Affine::IDENTITY)
    }

    /// `from_window` is from the window's coordinates to those of the views'
    /// parent.
    fn hit_test_all(&self, tags: &[i32], point: Point, from_window: Affine) -> Option<Target> {
        self.mounted(tags).rev().find_map(|(tag, view, data)| {
            let placement = placement(data);
            // A view scaled down to nothing can't be touched, or converted to.
            if data.hidden || placement.determinant() == 0.0 {
                return None;
            }
            let from_window = placement.inverse() * from_window;
            let local = from_window * point;
            let (itself, children) = match data.pointer_events {
                PointerEvents::None => (false, false),
                PointerEvents::BoxNone => (false, true),
                PointerEvents::BoxOnly => (true, false),
                _ => (true, true),
            };
            // Children can be outside of their parent, unless it cuts them off.
            let is_visible = !data.clips || boxes::inside(data).contains(local);
            let child = (children && is_visible)
                .then(|| {
                    let from_window = Affine::translate(view.scroll) * from_window;
                    self.hit_test_all(&view.children, point, from_window)
                })
                .flatten();
            child.or_else(|| {
                (itself && touchable_area(data).contains(local))
                    .then_some(Target { tag, from_window })
            })
        })
    }
}

/// From a view's coordinates to its parent's.
fn placement(data: &ViewData) -> Affine {
    let position = Vec2::new(data.frame.x.into(), data.frame.y.into());
    let center = size(data).to_vec2() / 2.0;
    let transform = data.transform;
    let transform = Affine::new(
        [
            transform.xx,
            transform.xy,
            transform.yx,
            transform.yy,
            transform.x0,
            transform.y0,
        ]
        .map(f64::from),
    );
    Affine::translate(position + center) * transform * Affine::translate(-center)
}

/// The closest a view can be scrolled to.
fn within(scroll: Vec2, data: &ViewData) -> Vec2 {
    let range = data.scroll_range;
    Vec2::new(
        scroll.x.clamp(0.0, range.x.into()),
        scroll.y.clamp(0.0, range.y.into()),
    )
}

/// Moves by whole physical pixels, so that what's scrolled stays sharp.
fn scrolled(transform: Affine, scroll: Vec2) -> Affine {
    let offset = linear(transform) * scroll.to_point();
    Affine::translate(-offset.round().to_vec2()) * transform
}

fn linear(transform: Affine) -> Affine {
    transform.with_translation(Vec2::ZERO)
}

fn blend(mode: runtime::BlendMode) -> BlendMode {
    use runtime::BlendMode as Mode;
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

pub fn size(data: &ViewData) -> Size {
    Size::new(data.frame.width.into(), data.frame.height.into())
}

fn touchable_area(data: &ViewData) -> Rect {
    let area = size(data).to_rect();
    let slop = &data.hit_slop;
    Rect::new(
        area.x0 - f64::from(slop.left),
        area.y0 - f64::from(slop.top),
        area.x1 + f64::from(slop.right),
        area.y1 + f64::from(slop.bottom),
    )
}

#[cfg(test)]
mod tests {
    use anyrender::{Scene, recording::RenderCommand};
    use runtime::{
        BorderStyle, BoxShadow, CornerRadii, CornerRadius, EdgeColors, Edges, Frame, Offset,
        Outline, Transform,
    };

    use super::*;

    fn view(x: f32, y: f32, width: f32, height: f32) -> ViewData {
        let sharp = CornerRadius {
            horizontal: 0.0,
            vertical: 0.0,
        };
        let none = Edges {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        };
        ViewData {
            frame: Frame {
                x,
                y,
                width,
                height,
            },
            transform: Transform {
                xx: 1.0,
                xy: 0.0,
                yx: 0.0,
                yy: 1.0,
                x0: 0.0,
                y0: 0.0,
            },
            hidden: false,
            background_color: 0xff00_0000,
            backgrounds: Vec::new(),
            shadows: Vec::new(),
            opacity: 1.0,
            blend_mode: runtime::BlendMode::Normal,
            isolated: false,
            corner_radii: CornerRadii {
                top_left: sharp,
                top_right: sharp,
                bottom_right: sharp,
                bottom_left: sharp,
            },
            border_widths: none,
            border_colors: EdgeColors {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            border_style: BorderStyle::Solid,
            outline: Outline {
                width: 0.0,
                offset: 0.0,
                color: 0,
                style: BorderStyle::Solid,
            },
            clips: false,
            pointer_events: PointerEvents::Auto,
            hit_slop: none,
            scroll_range: Offset { x: 0.0, y: 0.0 },
        }
    }

    fn insert(tree: &mut ViewTree, tag: i32, parent: i32, index: usize, view: ViewData) {
        tree.apply(MountOperation::Create { tag });
        tree.apply(MountOperation::Insert {
            tag,
            parent,
            index,
            view,
        });
    }

    /// A view with two children that overlap from (30, 10) to (40, 20) in the
    /// window. The second is in front, and reaches out of the parent.
    fn family() -> ViewTree {
        let mut tree = ViewTree::new();
        insert(&mut tree, 2, ROOT_TAG, 0, view(10.0, 0.0, 50.0, 50.0));
        insert(&mut tree, 6, 2, 0, view(20.0, 10.0, 100.0, 10.0));
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 30.0, 30.0));
        tree
    }

    fn hit(tree: &ViewTree, x: f64, y: f64) -> Option<i32> {
        tree.hit_test(Point::new(x, y)).map(|target| target.tag)
    }

    fn data(tree: &mut ViewTree, tag: i32) -> &mut ViewData {
        tree.view_mut(tag).data.as_mut().unwrap()
    }

    fn drawn(tree: &ViewTree) -> Vec<RenderCommand> {
        let mut scene = Scene::default();
        tree.draw(&mut scene, Size::new(200.0, 100.0), Affine::scale(2.0));
        scene.commands
    }

    #[test]
    fn finds_the_frontmost_view() {
        let tree = family();
        assert_eq!(hit(&tree, 15.0, 5.0), Some(4));
        assert_eq!(hit(&tree, 35.0, 15.0), Some(6));
        assert_eq!(hit(&tree, 55.0, 45.0), Some(2));
        assert_eq!(hit(&tree, 5.0, 5.0), None);
        // Outside of the parent.
        assert_eq!(
            tree.hit_test(Point::new(100.0, 15.0)),
            Some(Target {
                tag: 6,
                from_window: Affine::translate((-30.0, -10.0))
            })
        );
    }

    #[test]
    fn respects_pointer_events() {
        let mut tree = family();
        data(&mut tree, 6).pointer_events = PointerEvents::None;
        assert_eq!(hit(&tree, 35.0, 15.0), Some(4));
        data(&mut tree, 2).pointer_events = PointerEvents::BoxOnly;
        assert_eq!(hit(&tree, 35.0, 15.0), Some(2));
        data(&mut tree, 2).pointer_events = PointerEvents::BoxNone;
        assert_eq!(hit(&tree, 35.0, 15.0), Some(4));
        assert_eq!(hit(&tree, 55.0, 45.0), None);
    }

    #[test]
    fn extends_views_by_their_hit_slop() {
        let mut tree = family();
        data(&mut tree, 2).hit_slop.left = 6.0;
        assert_eq!(hit(&tree, 5.0, 45.0), Some(2));
        assert_eq!(hit(&tree, 3.0, 45.0), None);
    }

    #[test]
    fn follows_transforms() {
        let mut tree = family();
        // A quarter turn clockwise around (35, 25), then 10 to the right.
        data(&mut tree, 2).transform = Transform {
            xx: 0.0,
            xy: 1.0,
            yx: -1.0,
            yy: 0.0,
            x0: 10.0,
            y0: 0.0,
        };
        // The child that starts 20 along and 10 down now starts 10 from the
        // right and 20 down, and reaches out at the bottom.
        let target = tree.hit_test(Point::new(55.0, 90.0)).unwrap();
        assert_eq!(target.tag, 6);
        assert_eq!(
            target.from_window * Point::new(55.0, 90.0),
            Point::new(70.0, 5.0)
        );
        assert_eq!(hit(&tree, 100.0, 15.0), None);

        data(&mut tree, 6).transform.xx = 0.0;
        assert_eq!(hit(&tree, 55.0, 90.0), None);
    }

    #[test]
    fn leaves_out_hidden_views() {
        let mut tree = family();
        data(&mut tree, 6).hidden = true;
        assert_eq!(hit(&tree, 35.0, 15.0), Some(4));
        assert_eq!(drawn(&tree).len(), 2);
    }

    #[test]
    fn leaves_out_what_is_cut_off() {
        let mut tree = family();
        let parent = data(&mut tree, 2);
        parent.clips = true;
        parent.border_widths.left = 5.0;
        parent.corner_radii.top_left = CornerRadius {
            horizontal: 20.0,
            vertical: 20.0,
        };
        assert_eq!(hit(&tree, 55.0, 15.0), Some(6));
        assert_eq!(hit(&tree, 65.0, 15.0), None);
        assert_eq!(hit(&tree, 20.0, 25.0), Some(4));
        // On the border, and in the corner.
        assert_eq!(hit(&tree, 12.0, 25.0), Some(2));
        assert_eq!(hit(&tree, 16.0, 2.0), Some(2));
    }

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
    fn accepts_updates_of_the_root() {
        let mut tree = family();
        tree.apply(MountOperation::Update {
            tag: ROOT_TAG,
            view: view(0.0, 0.0, 300.0, 200.0),
        });
        assert_eq!(drawn(&tree).len(), 3);
        assert_eq!(hit(&tree, 5.0, 5.0), None);
    }

    #[test]
    fn forgets_removed_views() {
        let mut tree = family();
        tree.apply(MountOperation::Remove {
            tag: 6,
            parent: 2,
            index: 1,
        });
        tree.apply(MountOperation::Delete { tag: 6 });
        assert_eq!(hit(&tree, 35.0, 15.0), Some(4));
        assert_eq!(drawn(&tree).len(), 2);
    }

    /// The view fills the window, and scrolls 100 in both directions. The other
    /// is inside, and scrolls 50 down.
    fn nested_scroll_views() -> ViewTree {
        let mut tree = ViewTree::new();
        let mut scroll_view = |tag, parent, x, y| {
            let mut view = view(0.0, 0.0, 100.0, 100.0);
            view.clips = true;
            view.scroll_range = Offset { x, y };
            insert(&mut tree, tag, parent, 0, view);
        };
        scroll_view(2, ROOT_TAG, 100.0, 100.0);
        scroll_view(4, 2, 0.0, 50.0);
        insert(&mut tree, 6, 4, 0, view(0.0, 120.0, 100.0, 10.0));
        tree
    }

    #[test]
    fn scrolls_the_innermost_view_first() {
        let mut tree = nested_scroll_views();
        let point = Point::new(50.0, 90.0);
        assert!(tree.scroll(point, Vec2::new(0.0, 30.0)));
        assert_eq!(tree.take_scrolled(), [(4, Vec2::new(0.0, 30.0))]);
        assert_eq!(hit(&tree, 50.0, 90.0), Some(6));

        // It has 20 left, and doesn't scroll to the side.
        assert!(tree.scroll(point, Vec2::new(10.0, 40.0)));
        assert_eq!(
            tree.take_scrolled(),
            [(2, Vec2::new(10.0, 20.0)), (4, Vec2::new(0.0, 50.0))]
        );

        assert!(!tree.scroll(Point::new(50.0, 150.0), Vec2::new(0.0, 10.0)));
        assert!(tree.take_scrolled().is_empty());
    }

    #[test]
    fn scrolls_transformed_views_the_way_they_look() {
        let mut tree = nested_scroll_views();
        // Upside down and twice as large, so its top is at the bottom.
        data(&mut tree, 4).transform.yy = -2.0;
        assert!(!tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 0.0)));
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 10.0));
        assert_eq!(tree.take_scrolled(), [(2, Vec2::new(0.0, 10.0))]);
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, -10.0));
        assert_eq!(tree.take_scrolled(), [(4, Vec2::new(0.0, 5.0))]);
    }

    #[test]
    fn scrolls_back_when_the_content_shrinks() {
        let mut tree = nested_scroll_views();
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 50.0));
        tree.take_scrolled();
        let mut smaller = data(&mut tree, 4).clone();
        smaller.scroll_range.y = 20.0;
        tree.apply(MountOperation::Update {
            tag: 4,
            view: smaller,
        });
        assert_eq!(tree.take_scrolled(), [(4, Vec2::new(0.0, 20.0))]);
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
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 20.4));
        let drawn = drawn(&tree);
        let RenderCommand::Fill(last) = &drawn[4] else {
            panic!("expected a background, got {:?}", drawn[4]);
        };
        // At a scale of 2, on a whole pixel.
        assert_eq!(last.transform.translation(), Vec2::new(0.0, 199.0));

        // Faded views aren't given a layer either.
        let mut tree = nested_scroll_views();
        data(&mut tree, 6).opacity = 0.5;
        assert_eq!(super::tests::drawn(&tree).len(), 6);
    }
}
