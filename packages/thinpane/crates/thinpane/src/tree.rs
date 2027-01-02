use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Instant,
};

mod accessibility;
mod component_input;
mod components;
mod drawing;
mod focus;
mod gliding;
mod hit_testing;
mod keeping;
mod key_scrolling;
mod modals;
mod reading_order;
mod scrollbars;
mod scrolling;
mod selection;
mod snapping;
mod text_input;
mod text_runs;

use kurbo::{Affine, Rect, Size, Vec2};
use thinpane_runtime::{
    Accessibility, ERRORS_ROOT_TAG, MountOperation, Offset, TextCursor, TextLink, ViewData,
};
use thinpane_text::TextLayout;

use crate::{
    boxes, filter,
    image::{ImageEvent, ImageView},
    image_loader::ImageLoader,
    scrollbars::Scrollbars,
    text_input::TextField,
    visibility::FrameCount,
};

pub use accessibility::{ROOT, Request};
use component_input::InputMouse;
use components::{Custom, Part};
use focus::Focus;
use gliding::CALM;
pub use gliding::Throw;
pub use hit_testing::Target;
pub use key_scrolling::KeyScroll;
use modals::{Modal, stand_in, stand_in_view};
use reading_order::ReadingOrder;
use scrolling::ScrollState;
use selection::Selection;

/// What Fabric mounted, as needed to draw it and to find views under the pointer.
pub struct ViewTree {
    /// The tag of the view that contains the others.
    pub root: i32,
    /// By tag. Always contains the root.
    views: HashMap<i32, View>,
    /// What's nested in views of the app's components, by tag.
    parts: HashMap<i32, Part>,
    /// How many were drawn.
    frames: FrameCount,
    scrolling: ScrollState,
    /// Those whose image may have to be loaded, or is being loaded.
    loading: BTreeSet<i32>,
    /// Those of components that found out while drawing that they need images.
    wanting: RefCell<BTreeSet<i32>>,
    /// How many physical pixels a logical one is, for images.
    scale: f64,
    focus: Focus,
    reading_order: ReadingOrder,
    fields: BTreeSet<i32>,
    selection: Option<Selection>,
    /// From back to front.
    modals: Vec<Modal>,
    pub bars: Scrollbars,
    /// Whether the user doesn't want things to move.
    pub reduces_motion: bool,
    /// Whether the text cursor is seen, which blinks.
    shows_cursor: bool,
    /// Whether the window has the keyboard.
    is_active: bool,
    input_mouse: InputMouse,
    /// Asks for a frame, from any thread.
    frame_request: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct View {
    /// Set when it's inserted. The root may not have any, and doesn't need it.
    data: Option<ViewData>,
    text: Option<Text>,
    image: Option<ImageView>,
    input: Option<TextField>,
    /// If a component of the app draws it.
    custom: Option<Box<Custom>>,
    /// What assistive tools are told, if there's anything.
    accessibility: Option<Box<Accessibility>>,
    /// What can be pressed in its text.
    links: Vec<TextLink>,
    parent: Option<i32>,
    children: Vec<i32>,
    /// One for each child, kept until that child or something in it changes. Those
    /// out of view are skipped by looking at nothing else.
    extents: Vec<Cell<Option<Extent>>>,
    /// How far its content moved up and to the left.
    scroll: Vec2,
}

/// What a view and its children cover.
#[derive(Clone, Copy)]
struct Extent {
    /// Everything that drawing them can touch.
    drawn: Rect,
    /// Where they can be touched.
    touchable: Rect,
}

struct Text {
    origin: Vec2,
    /// Of the space for it, without the view's padding and border.
    size: Size,
    layout: Arc<TextLayout>,
    selectable: bool,
    /// 0 if the app doesn't choose.
    selection_color: u32,
    /// Of the parts that have one of their own.
    cursors: Vec<TextCursor>,
}

impl Text {
    fn bounds(&self) -> Rect {
        self.layout.bounds() + self.origin
    }
}

impl ViewTree {
    /// That of a window whose root view has this tag.
    pub fn new(root: i32) -> Self {
        Self {
            root,
            views: HashMap::from([root, ERRORS_ROOT_TAG].map(|tag| (tag, View::default()))),
            parts: HashMap::new(),
            frames: FrameCount::default(),
            scrolling: ScrollState::default(),
            loading: BTreeSet::new(),
            wanting: RefCell::default(),
            scale: 1.0,
            focus: Focus::default(),
            reading_order: ReadingOrder::default(),
            fields: BTreeSet::new(),
            selection: None,
            modals: Vec::new(),
            bars: Scrollbars::new(),
            reduces_motion: false,
            shows_cursor: false,
            is_active: false,
            input_mouse: InputMouse::default(),
            frame_request: Arc::new(|| {}),
        }
    }

    /// Views of components need frames when something changes that isn't in the tree.
    pub fn set_frame_request(&mut self, request: impl Fn() + Send + Sync + 'static) {
        self.frame_request = Arc::new(request);
    }

    pub fn apply(&mut self, transaction: Vec<MountOperation>) {
        if !transaction.is_empty() {
            self.reading_order.forget();
        }
        let mut before: HashMap<_, _> = self
            .scrolling
            .scrollable
            .iter()
            .map(|&tag| (tag, self.kept(tag)))
            .collect();
        let focused = self.close_modals(&transaction);
        let modals = self.modals.len();
        let mut operations = transaction.into_iter().peekable();
        while let Some(operation) = operations.next_if(|operation| !is_command(operation)) {
            self.apply_one(operation);
        }
        for tag in self.scrolling.scrollable.clone() {
            self.keep_scroll(tag, &before.remove(&tag).unwrap_or_default());
        }
        self.open_modals(modals, &focused);
        operations.for_each(|operation| self.apply_one(operation));
        self.check_focus();
        self.restore_focus(&focused);
        self.check_selection();
        self.follow_cursor();
    }

    fn apply_one(&mut self, operation: MountOperation) {
        match operation {
            MountOperation::Create { tag } => {
                self.views.insert(tag, View::default());
            }
            MountOperation::Delete { tag } => {
                if !self.is_closing(tag) {
                    self.delete(tag);
                }
            }
            MountOperation::SetElement {
                tag,
                element,
                context,
            } => self.set_element(tag, element, context),
            MountOperation::SetModal { tag, animation } => self.set_modal(tag, animation),
            MountOperation::Insert {
                tag,
                parent,
                index,
                view,
            } => {
                if let Some(nested) = self.nested_mut(parent) {
                    nested.insert(index, tag);
                    self.set_around(tag, Some(parent));
                    self.forget_drawing(parent);
                    self.update(tag, view);
                    return;
                }
                let child = if self.is_modal(tag) {
                    let child = stand_in(tag);
                    self.views.insert(child, stand_in_view(&view));
                    child
                } else {
                    if self.parts.contains_key(&tag) {
                        // It isn't in a view of a component, so it doesn't mean anything.
                        self.views.insert(tag, stand_in_view(&view));
                    }
                    tag
                };
                let around = self.view_mut(parent);
                around.children.insert(index, child);
                around.extents.insert(index, Cell::default());
                self.view_mut(child).parent = Some(parent);
                self.view_mut(tag).links.clear();
                self.forget_extent(parent);
                self.update(tag, view);
            }
            MountOperation::Remove { parent, .. } if self.is_closing(parent) => {}
            MountOperation::Remove { tag, parent, index } => {
                if let Some(nested) = self.nested_mut(parent) {
                    nested.remove(index);
                    self.set_around(tag, None);
                    self.forget_drawing(parent);
                    return;
                }
                let around = self.view_mut(parent);
                let tag = around.children.remove(index);
                around.extents.remove(index);
                self.view_mut(tag).parent = None;
                self.forget_extent(parent);
            }
            MountOperation::Update { tag, view } => self.update(tag, view),
            MountOperation::SetAccessibility { tag, accessibility } => {
                if !self.parts.contains_key(&tag) {
                    self.view_mut(tag).accessibility = accessibility;
                }
            }
            MountOperation::SetText {
                tag,
                area,
                layout,
                selectable,
                selection_color,
                cursors,
            } => {
                self.view_mut(tag).text = Some(Text {
                    origin: Vec2::new(area.x.into(), area.y.into()),
                    size: Size::new(area.width.into(), area.height.into()),
                    layout,
                    selectable,
                    selection_color,
                    cursors,
                });
                self.update_selection(tag);
                self.forget_extent(tag);
            }
            MountOperation::SetLinks { tag, links } => self.view_mut(tag).links = links,
            MountOperation::SetImage { tag, image } => {
                let view = self.view_mut(tag);
                view.image.get_or_insert_default().set(image);
                self.loading.insert(tag);
            }
            MountOperation::ScrollTo {
                tag,
                offset,
                animated,
            } => self.follow_app(tag, Vec2::new(offset.x.into(), offset.y.into()), animated),
            MountOperation::ScrollToEnd { tag, animated } => {
                if let Some(View {
                    data: Some(data), ..
                }) = self.views.get(&tag)
                {
                    // Wherever that is once it gets there.
                    let end = match (data.scrolling.horizontal, data.scrolling.is_mirrored) {
                        (true, false) => Vec2::new(f64::MAX, 0.0),
                        (true, true) => Vec2::new(f64::MIN, 0.0),
                        (false, _) => Vec2::new(0.0, f64::MAX),
                    };
                    self.follow_app(tag, end, animated);
                }
            }
            MountOperation::FlashScrollbars { tag } => self.bars.show(tag),
            MountOperation::Focus { tag } => self.focus(tag),
            MountOperation::Blur { tag } => self.blur(tag),
            MountOperation::PointTo { tag } => self.point_to(tag),
            MountOperation::SetTextInput { .. } | MountOperation::EditText { .. } => {
                self.apply_to_field(operation);
            }
        }
    }

    /// Scrolls a view because the app says so.
    fn follow_app(&mut self, tag: i32, offset: Vec2, animated: bool) {
        if animated {
            self.glide_to(tag, offset, CALM, Instant::now());
        } else {
            self.scroll_to(tag, offset);
        }
    }

    fn delete(&mut self, tag: i32) {
        if self.focused() == Some(tag)
            && let Some(input) = self.input(tag)
        {
            input.set_focused(false);
        }
        self.views.remove(&tag);
        self.parts.remove(&tag);
        self.scrolling.remove(tag);
        self.loading.remove(&tag);
        self.fields.remove(&tag);
        self.bars.remove(tag);
    }

    fn update(&mut self, tag: i32, data: ViewData) {
        if self.parts.contains_key(&tag) {
            return;
        }
        let Offset { x, y } = data.scrolling.range;
        // One that can't scroll yet may have to when it gets more items, and one
        // that can't any more may have to scroll back.
        let scrolls = x > 0.0 || y > 0.0 || data.scrolling.keeps_from >= 0;
        self.view_mut(tag).data = Some(data);
        self.forget_extent(tag);
        if scrolls {
            self.scrolling.scrollable.insert(tag);
        }
    }

    /// Loads the images that are needed, or finds out whether that is done. It has to be
    /// called before drawing. Returns what to tell the app.
    pub fn load_images(&mut self, loader: &mut ImageLoader, scale: f64) -> Vec<(i32, ImageEvent)> {
        if self.scale != scale {
            self.scale = scale;
            let images = self
                .views
                .iter()
                .filter(|(_, view)| view.image.is_some() || view.custom.is_some());
            self.loading.extend(images.map(|(tag, _)| *tag));
        }
        self.loading.append(self.wanting.get_mut());
        self.frames.advance();
        let mut events = Vec::new();
        let mut changed = Vec::new();
        self.loading.retain(|tag| {
            let Some(view) = self.views.get_mut(tag) else {
                return false;
            };
            if let Some(custom) = &mut view.custom {
                let (is_done, is_changed) = custom.load_images(loader, scale, &mut events);
                changed.extend(is_changed.then_some(*tag));
                return !is_done;
            }
            view.image.as_mut().is_some_and(|image| {
                let is_done = image.load(loader, scale, |event| events.push((*tag, event)));
                !is_done
            })
        });
        for tag in changed {
            self.forget_drawing(tag);
        }
        events
    }

    /// Whether drawing found out about more images, so that `load_images` has to be called
    /// again.
    pub fn wants_images(&self) -> bool {
        !self.wanting.borrow().is_empty()
    }

    pub fn awaits_images(&self) -> bool {
        !self.loading.is_empty()
    }

    /// What to tell the app about downloads since the last call. It's also part of
    /// what `load_images` returns.
    pub fn image_progress(&mut self) -> Vec<(i32, ImageEvent)> {
        let mut events = Vec::new();
        for tag in &self.loading {
            let image = self.views.get_mut(tag).and_then(|view| view.image.as_mut());
            if let Some(image) = image {
                image.report_progress(&mut |event| events.push((*tag, event)));
            }
        }
        events
    }

    fn view_mut(&mut self, tag: i32) -> &mut View {
        self.views
            .get_mut(&tag)
            .expect("Fabric creates views before it uses them")
    }

    /// From a view's coordinates to the window's.
    fn to_window(&self, mut tag: i32) -> Affine {
        let mut to_window = Affine::IDENTITY;
        while let Some(parent) = self.views.get(&tag).and_then(|view| view.parent) {
            let (_, data) = self.mounted(tag);
            let to_parent = Affine::translate(-self.views[&parent].scroll) * placement(data);
            to_window = to_parent * to_window;
            tag = parent;
        }
        to_window
    }

    /// Has to be called when a view changes. Those around it depend on it.
    fn forget_extent(&mut self, mut tag: i32) {
        while let Some(parent) = self.views[&tag].parent {
            let view = &self.views[&parent];
            let index = view.children.iter().position(|child| *child == tag);
            let index = index.expect("parents have their children");
            // Without one, none of those around it used it.
            if view.extents[index].take().is_none() {
                return;
            }
            tag = parent;
        }
    }

    /// A view in the tree, with its data.
    fn mounted(&self, tag: i32) -> (&View, &ViewData) {
        let view = &self.views[&tag];
        let data = view.data.as_ref();
        (view, data.expect("views have data once inserted"))
    }

    /// What a view and its children cover in its coordinates, before its own
    /// filters.
    fn extent(&self, view: &View, data: &ViewData) -> Extent {
        // Children can be touched where the view itself can't.
        let mut extent = Extent {
            drawn: boxes::bounds(data),
            touchable: boxes::touchable(data).union(size(data).to_rect()),
        };
        if !data.clips {
            if let Some(text) = &view.text {
                extent.drawn = extent.drawn.union(text.bounds());
            }
            for (_, child) in self.children(view, |_| true) {
                extent.drawn = extent.drawn.union(child.drawn - view.scroll);
                extent.touchable = extent.touchable.union(child.touchable - view.scroll);
            }
        }
        extent
    }

    /// A view's children that pass a check, and what they cover in the coordinates
    /// of its content.
    fn children(
        &self,
        view: &View,
        check: impl Fn(&Extent) -> bool,
    ) -> impl DoubleEndedIterator<Item = (i32, Extent)> {
        let children = view.children.iter().zip(&view.extents);
        children.filter_map(move |(tag, extent)| {
            let extent = extent.get().unwrap_or_else(|| {
                let (view, data) = self.mounted(*tag);
                let inside = self.extent(view, data);
                let placement = placement(data);
                let drawn = grow(inside.drawn, filter::reach(data));
                let new = Extent {
                    drawn: placement.transform_rect_bbox(drawn),
                    touchable: placement.transform_rect_bbox(inside.touchable),
                };
                extent.set(Some(new));
                new
            });
            check(&extent).then_some((*tag, extent))
        })
    }
}

/// Moves each side by as much as `reach` is from zero on that side.
fn grow(rect: Rect, reach: Rect) -> Rect {
    Rect::new(
        rect.x0 + reach.x0,
        rect.y0 + reach.y0,
        rect.x1 + reach.x1,
        rect.y1 + reach.y1,
    )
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

/// These depend on what the rest of the transaction did.
fn is_command(operation: &MountOperation) -> bool {
    matches!(
        operation,
        MountOperation::ScrollTo { .. }
            | MountOperation::ScrollToEnd { .. }
            | MountOperation::FlashScrollbars { .. }
            | MountOperation::Focus { .. }
            | MountOperation::Blur { .. }
            | MountOperation::PointTo { .. }
            | MountOperation::EditText { .. }
    )
}

fn linear(transform: Affine) -> Affine {
    transform.with_translation(Vec2::ZERO)
}

pub fn size(data: &ViewData) -> Size {
    Size::new(data.frame.width.into(), data.frame.height.into())
}

#[cfg(test)]
mod tests {
    use anyrender::{Scene, recording::RenderCommand};
    use kurbo::Point;
    use thinpane_runtime::{
        BorderStyle, CornerRadii, CornerRadius, Cursor, EdgeColors, Edges, Frame, Offset, Outline,
        PointerEvents, ROOT_TAG, Scrolling, SelectionRole, Snapping, Transform,
    };
    use thinpane_text::{Bounds, Paragraph, Run, Style, TextContext};

    use super::*;

    pub(super) fn view(x: f32, y: f32, width: f32, height: f32) -> ViewData {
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
            filters: Vec::new(),
            backdrop_filters: Vec::new(),
            opacity: 1.0,
            blend_mode: thinpane_runtime::BlendMode::Normal,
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
            cursor: Cursor::Auto,
            focusable: false,
            accepts_drops: false,
            selection_role: SelectionRole::None,
            selection_rows: Vec::new(),
            can_be_pulled: false,
            hit_slop: none,
            scrolling: Scrolling {
                range: Offset { x: 0.0, y: 0.0 },
                horizontal: false,
                is_mirrored: false,
                enabled: true,
                keeps_from: -1,
                follows_within: -1.0,
                has_horizontal_bar: true,
                has_vertical_bar: true,
                keeps_bars: false,
                has_white_bars: false,
                deceleration_rate: 0.998,
            },
            snapping: Snapping {
                offsets: Vec::new(),
                interval: 0.0,
                shift: 0.0,
                is_free_before: false,
                is_free_after: false,
                one_at_a_time: false,
            },
        }
    }

    pub(super) fn insert(tree: &mut ViewTree, tag: i32, parent: i32, index: usize, view: ViewData) {
        tree.apply(vec![
            MountOperation::Create { tag },
            MountOperation::Insert {
                tag,
                parent,
                index,
                view,
            },
        ]);
    }

    /// Gives a view text that can be selected.
    pub(super) fn set_text(tree: &mut ViewTree, tag: i32, text: &str) {
        let bounds = Bounds {
            min_width: 0.0,
            max_width: f32::INFINITY,
            min_height: 0.0,
            max_height: f32::INFINITY,
            scale: 1.0,
        };
        let runs = [Run::text(text, Style::default())];
        let layout = TextContext::default().layout(&runs, Paragraph::default(), bounds);
        tree.views.get_mut(&tag).unwrap().text = Some(Text {
            origin: Vec2::new(5.0, 6.0),
            size: Size::new(90.0, 12.0),
            layout: Arc::new(layout),
            selectable: true,
            selection_color: 0,
            cursors: Vec::new(),
        });
    }

    /// A view with two children that overlap from (30, 10) to (40, 20) in the
    /// window. The second is in front, and reaches out of the parent.
    pub(super) fn family() -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        insert(&mut tree, 2, ROOT_TAG, 0, view(10.0, 0.0, 50.0, 50.0));
        insert(&mut tree, 6, 2, 0, view(20.0, 10.0, 100.0, 10.0));
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 30.0, 30.0));
        tree
    }

    pub(super) fn hit(tree: &ViewTree, x: f64, y: f64) -> Option<i32> {
        tree.hit_test(Point::new(x, y)).map(|target| target.tag)
    }

    pub(super) fn data(tree: &mut ViewTree, tag: i32) -> &mut ViewData {
        tree.forget_extent(tag);
        tree.view_mut(tag).data.as_mut().unwrap()
    }

    pub(super) fn drawn(tree: &ViewTree) -> Vec<RenderCommand> {
        let mut scene = Scene::default();
        tree.draw(&mut scene, Size::new(200.0, 100.0), Affine::scale(2.0));
        scene.commands
    }

    #[test]
    fn notices_what_changed_inside() {
        let mut tree = family();
        insert(&mut tree, 8, 6, 0, view(0.0, 0.0, 10.0, 10.0));
        let far = |tree: &ViewTree| (hit(tree, 190.0, 95.0), drawn(tree).len());
        let before = far(&tree);
        assert_eq!(before.0, None);

        // Far outside of all those around it.
        let moved = MountOperation::Update {
            tag: 8,
            view: view(155.0, 80.0, 10.0, 10.0),
        };
        tree.apply(vec![moved]);
        assert_eq!(far(&tree), (Some(8), before.1));
        // One further in, scrolled to just above its parent.
        insert(&mut tree, 10, 8, 0, view(0.0, 285.0, 10.0, 10.0));
        assert_eq!(far(&tree), (Some(8), before.1));
        data(&mut tree, 8).scrolling.range = Offset { x: 0.0, y: 300.0 };
        assert_eq!(far(&tree), (Some(8), before.1));
        tree.scroll_to(8, Vec2::new(0.0, 300.0));
        assert_eq!(hit(&tree, 190.0, 80.0), Some(10));
        assert_eq!(drawn(&tree).len(), before.1 + 1);

        let removed = MountOperation::Remove {
            tag: 8,
            parent: 6,
            index: 0,
        };
        tree.apply(vec![removed]);
        assert_eq!(far(&tree).0, None);
    }

    #[test]
    fn leaves_out_hidden_views() {
        let mut tree = family();
        data(&mut tree, 6).hidden = true;
        assert_eq!(hit(&tree, 35.0, 15.0), Some(4));
        assert_eq!(drawn(&tree).len(), 2);
    }

    #[test]
    fn accepts_updates_of_the_root() {
        let mut tree = family();
        tree.apply(vec![MountOperation::Update {
            tag: ROOT_TAG,
            view: view(0.0, 0.0, 300.0, 200.0),
        }]);
        assert_eq!(drawn(&tree).len(), 3);
        assert_eq!(hit(&tree, 5.0, 5.0), None);
    }

    #[test]
    fn forgets_removed_views() {
        let mut tree = family();
        tree.apply(vec![
            MountOperation::Remove {
                tag: 6,
                parent: 2,
                index: 1,
            },
            MountOperation::Delete { tag: 6 },
        ]);
        assert_eq!(hit(&tree, 35.0, 15.0), Some(4));
        assert_eq!(drawn(&tree).len(), 2);
    }

    /// The view fills the window, and scrolls 100 in both directions. The other
    /// is inside, and scrolls 50 down.
    pub(super) fn nested_scroll_views() -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut scroll_view = |tag, parent, x, y| {
            let mut view = view(0.0, 0.0, 100.0, 100.0);
            view.clips = true;
            view.scrolling.range = Offset { x, y };
            insert(&mut tree, tag, parent, 0, view);
        };
        scroll_view(2, ROOT_TAG, 100.0, 100.0);
        scroll_view(4, 2, 0.0, 50.0);
        insert(&mut tree, 6, 4, 0, view(0.0, 120.0, 100.0, 10.0));
        tree
    }
}
