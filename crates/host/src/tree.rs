use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
    time::Instant,
};

mod accessibility;
mod components;
mod focus;
mod key_scrolling;
mod modals;
mod scrollbars;
mod scrolling;
mod selection;
mod snapping;
mod text_input;
mod text_runs;

use anyrender::PaintScene;
use kurbo::{Affine, Point, Rect, Shape, Size, Vec2};
use peniko::{BlendMode, Compose, Fill, Mix};
use runtime::{
    Accessibility, Cursor, ERRORS_ROOT_TAG, MountOperation, Offset, PointerEvents, TextLink,
    ViewData,
};
use text::TextLayout;

use crate::{
    boxes, filter,
    image::{ImageEvent, ImageView},
    image_loader::ImageLoader,
    scrollbars::Scrollbars,
    text_input::TextField,
    visibility::FrameCount,
};

pub use accessibility::{ROOT, Request};
use components::{Custom, Part};
use focus::Focus;
pub use key_scrolling::KeyScroll;
use modals::{Modal, stand_in, stand_in_view};
use scrolling::{CALM, Glide, LastSwipe};
pub use scrolling::{QUICK, Throw};
use selection::Selection;
use snapping::Turn;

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
    /// Those whose scroll offset may change with their content.
    scrollable: BTreeSet<i32>,
    /// Which were scrolled since the app was told.
    scrolled: BTreeSet<i32>,
    /// Those that are on their way somewhere.
    glides: BTreeMap<i32, Glide>,
    /// The last swipe that each view went on after, even if it has stopped.
    last_swipes: BTreeMap<i32, LastSwipe>,
    /// Those that aren't any more since the app was told.
    arrived: Vec<i32>,
    /// The last use of the wheel on a view that snaps.
    turn: Option<Turn>,
    /// Those whose image may have to be loaded, or is being loaded.
    loading: BTreeSet<i32>,
    /// Those of components that found out while drawing that they need images.
    wanting: RefCell<BTreeSet<i32>>,
    /// How many physical pixels a logical one is, for images.
    scale: f64,
    focus: Focus,
    fields: BTreeSet<i32>,
    selection: Option<Selection>,
    /// From back to front.
    modals: Vec<Modal>,
    pub bars: Scrollbars,
    /// Whether the user doesn't want things to move.
    pub reduces_motion: bool,
    /// Whether the text cursor is seen, which blinks.
    pub shows_cursor: bool,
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
    layout: Arc<TextLayout>,
    selectable: bool,
    /// 0 if the app doesn't choose.
    selection_color: u32,
}

impl Text {
    fn bounds(&self) -> Rect {
        self.layout.bounds() + self.origin
    }
}

/// A view that can be touched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub tag: i32,
    /// What it is in the view, if a component of the app draws that and says so.
    pub part: Option<i32>,
    /// From the window's coordinates to its own.
    pub from_window: Affine,
    /// Its own, or that of the nearest view around it that has one.
    pub cursor: Cursor,
}

impl Target {
    /// What the app is told about, which is the part if there's one.
    pub fn touched(&self) -> i32 {
        self.part.unwrap_or(self.tag)
    }

    /// What was clicked, if a button went down on another one and up on this one.
    pub fn clicked(self, pressed: Option<Self>) -> Option<Self> {
        let pressed = pressed.filter(|pressed| pressed.tag == self.tag)?;
        // On two parts, it's what they're both in.
        let part = self.part.filter(|part| pressed.part == Some(*part));
        Some(Self { part, ..self })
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
            scrollable: BTreeSet::new(),
            scrolled: BTreeSet::new(),
            glides: BTreeMap::new(),
            last_swipes: BTreeMap::new(),
            arrived: Vec::new(),
            turn: None,
            loading: BTreeSet::new(),
            wanting: RefCell::default(),
            scale: 1.0,
            focus: Focus::default(),
            fields: BTreeSet::new(),
            selection: None,
            modals: Vec::new(),
            bars: Scrollbars::new(),
            reduces_motion: false,
            shows_cursor: false,
        }
    }

    pub fn apply(&mut self, transaction: Vec<MountOperation>) {
        let mut before: HashMap<_, _> = self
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
        for tag in self.scrollable.clone() {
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
                x,
                y,
                layout,
                selectable,
                selection_color,
            } => {
                self.view_mut(tag).text = Some(Text {
                    origin: Vec2::new(x.into(), y.into()),
                    layout,
                    selectable,
                    selection_color,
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
        self.views.remove(&tag);
        self.parts.remove(&tag);
        self.scrollable.remove(&tag);
        self.loading.remove(&tag);
        self.fields.remove(&tag);
        self.bars.remove(tag);
        self.glides.remove(&tag);
        self.last_swipes.remove(&tag);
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
            self.scrollable.insert(tag);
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
                let clip = window.expand();
                let blend = BlendMode::default();
                scene.push_layer(
                    Fill::NonZero,
                    blend,
                    opacity,
                    Affine::IDENTITY,
                    &clip,
                    None,
                    None,
                );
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
        // The view and its children fade and mix as one, wherever they overlap.
        let blend = blend(data.blend_mode);
        let is_group = data.opacity < 1.0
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
                data.opacity,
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

    /// The frontmost view that can be touched at a point in the window.
    pub fn hit_test(&self, point: Point) -> Option<Target> {
        let (from_window, cursor) = (Affine::IDENTITY, Cursor::Auto);
        match self.front_modal() {
            Some(modal) => self.hit_test_view(modal, point, from_window, cursor),
            None => self.hit_test_children(&self.views[&self.root], point, from_window, cursor),
        }
    }

    /// `from_window` is from the window's coordinates to the parent's.
    fn hit_test_children(
        &self,
        parent: &View,
        point: Point,
        from_window: Affine,
        cursor: Cursor,
    ) -> Option<Target> {
        let from_window = Affine::translate(parent.scroll) * from_window;
        let in_content = from_window * point;
        // With room for rounding errors.
        let is_near = |extent: &Extent| extent.touchable.inflate(1.0, 1.0).contains(in_content);
        self.children(parent, is_near)
            .rev()
            .find_map(|(tag, _)| self.hit_test_view(tag, point, from_window, cursor))
    }

    /// `from_window` is to the coordinates of the content it's in.
    fn hit_test_view(
        &self,
        tag: i32,
        point: Point,
        from_window: Affine,
        cursor: Cursor,
    ) -> Option<Target> {
        let (view, data) = self.mounted(tag);
        let placement = placement(data);
        // A view scaled down to nothing can't be touched, or converted to.
        if data.hidden || placement.determinant() == 0.0 {
            return None;
        }
        let from_window = placement.inverse() * from_window;
        let local = from_window * point;
        // They're in front of what scrolls.
        if self.is_on_scrollbar(tag, local) {
            let cursor = Cursor::Default;
            return Some(Target {
                tag,
                part: None,
                from_window,
                cursor,
            });
        }
        let is_selectable = view.text.as_ref().is_some_and(|text| text.selectable);
        let cursor = match data.cursor {
            Cursor::Auto if is_selectable && cursor == Cursor::Auto => Cursor::Text,
            Cursor::Auto => cursor,
            own => own,
        };
        let (itself, children) = match data.pointer_events {
            PointerEvents::None => (false, false),
            PointerEvents::BoxNone => (false, true),
            PointerEvents::BoxOnly => (true, false),
            _ => (true, true),
        };
        // Children can be outside of their parent, unless it cuts them off.
        let is_visible = !data.clips || boxes::inside(data).contains(local);
        let child = (children && is_visible)
            .then(|| self.hit_test_children(view, point, from_window, cursor))
            .flatten();
        child.or_else(|| {
            (itself && boxes::is_touchable(data, local)).then(|| Target {
                tag,
                part: self.find_part(tag, local).filter(|_| children),
                from_window,
                cursor,
            })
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

#[cfg(test)]
mod tests {
    use anyrender::{Scene, recording::RenderCommand};
    use runtime::{
        BorderStyle, BoxShadow, CornerRadii, CornerRadius, EdgeColors, Edges, Filter, FilterKind,
        Frame, Offset, Outline, ROOT_TAG, Scrolling, Snapping, Transform,
    };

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
            cursor: Cursor::Auto,
            focusable: false,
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

    /// A view with two children that overlap from (30, 10) to (40, 20) in the
    /// window. The second is in front, and reaches out of the parent.
    pub(super) fn family() -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        insert(&mut tree, 2, ROOT_TAG, 0, view(10.0, 0.0, 50.0, 50.0));
        insert(&mut tree, 6, 2, 0, view(20.0, 10.0, 100.0, 10.0));
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 30.0, 30.0));
        tree
    }

    fn hit(tree: &ViewTree, x: f64, y: f64) -> Option<i32> {
        tree.hit_test(Point::new(x, y)).map(|target| target.tag)
    }

    fn data(tree: &mut ViewTree, tag: i32) -> &mut ViewData {
        tree.forget_extent(tag);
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
                part: None,
                from_window: Affine::translate((-30.0, -10.0)),
                cursor: Cursor::Auto,
            })
        );
    }

    #[test]
    fn loses_focus_with_the_view() {
        let mut tree = family();
        data(&mut tree, 6).focusable = true;
        let focus = |tree: &mut ViewTree| {
            tree.apply(vec![MountOperation::Focus { tag: 6 }]);
            assert_eq!(tree.take_focus_change(), Some((None, Some(6))));
        };
        let lost = Some((Some(6), None));

        // This one can't be focused.
        tree.apply(vec![MountOperation::Focus { tag: 4 }]);
        assert_eq!(tree.take_focus_change(), None);

        focus(&mut tree);
        tree.apply(vec![MountOperation::Blur { tag: 4 }]);
        assert_eq!(tree.take_focus_change(), None);
        tree.apply(vec![MountOperation::Blur { tag: 6 }]);
        assert_eq!(tree.take_focus_change(), lost);

        // With the view around it.
        focus(&mut tree);
        let mut hidden = view(10.0, 0.0, 50.0, 50.0);
        hidden.hidden = true;
        tree.apply(vec![MountOperation::Update {
            tag: 2,
            view: hidden,
        }]);
        assert_eq!(tree.take_focus_change(), lost);

        data(&mut tree, 2).hidden = false;
        focus(&mut tree);
        let index = tree.views[&2].children.iter().position(|tag| *tag == 6);
        tree.apply(vec![
            MountOperation::Remove {
                tag: 6,
                parent: 2,
                index: index.unwrap(),
            },
            MountOperation::Delete { tag: 6 },
        ]);
        assert_eq!(tree.take_focus_change(), lost);
    }

    #[test]
    fn inherits_cursors() {
        let mut tree = family();
        data(&mut tree, 2).cursor = Cursor::Pointer;
        data(&mut tree, 6).cursor = Cursor::Text;
        let cursor = |x, y| tree.hit_test(Point::new(x, y)).unwrap().cursor;
        assert_eq!(cursor(15.0, 5.0), Cursor::Pointer);
        assert_eq!(cursor(35.0, 15.0), Cursor::Text);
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
        assert_eq!(hit(&tree, 16.0, 2.0), None);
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
        tree.apply(vec![MountOperation::Update {
            tag: ROOT_TAG,
            view: view(0.0, 0.0, 300.0, 200.0),
        }]);
        assert_eq!(drawn(&tree).len(), 3);
        assert_eq!(hit(&tree, 5.0, 5.0), None);
    }

    #[test]
    fn ignores_cut_off_corners() {
        let mut tree = family();
        let corner = CornerRadius {
            horizontal: 10.0,
            vertical: 10.0,
        };
        data(&mut tree, 6).corner_radii.top_left = corner;
        // In the corner of the last one is the other child.
        assert_eq!(hit(&tree, 31.0, 11.0), Some(4));
        assert_eq!(hit(&tree, 39.0, 19.0), Some(6));
        // They're around the larger area too.
        let slop = &mut data(&mut tree, 6).hit_slop;
        (slop.left, slop.top) = (10.0, 10.0);
        assert_eq!(hit(&tree, 31.0, 11.0), Some(6));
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
    fn nested_scroll_views() -> ViewTree {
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

    #[test]
    fn scrolls_the_innermost_view_first() {
        let mut tree = nested_scroll_views();
        let point = Point::new(50.0, 90.0);
        assert_eq!(tree.scroll(point, Vec2::new(0.0, 30.0), None), Some(4));
        assert_eq!(tree.take_scrolled(), [(4, Vec2::new(0.0, 30.0))]);
        assert_eq!(hit(&tree, 50.0, 90.0), Some(6));

        // It has 20 left, and doesn't scroll to the side.
        assert_eq!(tree.scroll(point, Vec2::new(10.0, 40.0), None), Some(4));
        assert_eq!(
            tree.take_scrolled(),
            [(2, Vec2::new(10.0, 20.0)), (4, Vec2::new(0.0, 50.0))]
        );

        assert_eq!(
            tree.scroll(Point::new(50.0, 150.0), Vec2::new(0.0, 10.0), None),
            None
        );
        assert!(tree.take_scrolled().is_empty());

        // The other way, but the user can't scroll the inner one any more.
        data(&mut tree, 4).scrolling.enabled = false;
        assert_eq!(
            tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, -5.0), None),
            Some(2)
        );
    }

    #[test]
    fn scrolls_transformed_views_the_way_they_look() {
        let mut tree = nested_scroll_views();
        // Upside down and twice as large, so its top is at the bottom.
        data(&mut tree, 4).transform.yy = -2.0;
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 10.0), None);
        assert_eq!(tree.take_scrolled(), [(2, Vec2::new(0.0, 10.0))]);
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, -10.0), None);
        assert_eq!(tree.take_scrolled(), [(4, Vec2::new(0.0, 5.0))]);
    }

    #[test]
    fn scrolls_back_when_the_content_shrinks() {
        let mut tree = nested_scroll_views();
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 50.0), None);
        tree.take_scrolled();
        let mut smaller = data(&mut tree, 4).clone();
        smaller.scrolling.range.y = 20.0;
        tree.apply(vec![MountOperation::Update {
            tag: 4,
            view: smaller,
        }]);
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
        assert_eq!(super::tests::drawn(&tree).len(), 6);
    }

    #[test]
    fn scrolls_when_the_app_says_so() {
        let mut tree = nested_scroll_views();
        let offset = Offset { x: 10.0, y: 500.0 };
        tree.apply(vec![
            MountOperation::ScrollTo {
                tag: 2,
                offset,
                animated: false,
            },
            MountOperation::ScrollToEnd {
                tag: 4,
                animated: false,
            },
            // It's gone.
            MountOperation::ScrollTo {
                tag: 8,
                offset,
                animated: false,
            },
            MountOperation::ScrollToEnd {
                tag: 8,
                animated: false,
            },
        ]);
        assert_eq!(
            tree.take_scrolled(),
            [(2, Vec2::new(10.0, 100.0)), (4, Vec2::new(0.0, 50.0))]
        );
        data(&mut tree, 2).scrolling.horizontal = true;
        tree.apply(vec![MountOperation::ScrollToEnd {
            tag: 2,
            animated: false,
        }]);
        assert_eq!(tree.take_scrolled(), [(2, Vec2::new(100.0, 0.0))]);
    }

    /// Adds an item of 50 before others in a view that keeps its place, and
    /// returns how far that's scrolled then.
    fn scroll_after_adding_an_item(from: f64, follows_within: f32) -> f64 {
        let mut tree = ViewTree::new(ROOT_TAG);
        let scroll_view = |range| {
            let mut view = view(0.0, 0.0, 100.0, 100.0);
            view.scrolling.range.y = range;
            view.scrolling.keeps_from = 0;
            view.scrolling.follows_within = follows_within;
            view
        };
        insert(&mut tree, 2, ROOT_TAG, 0, scroll_view(100.0));
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 100.0, 200.0));
        for (index, tag) in [6, 8, 10, 12].into_iter().enumerate() {
            let y = index as f32 * 50.0;
            insert(&mut tree, tag, 4, index, view(0.0, y, 100.0, 50.0));
        }
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, from), None);

        let update = |tag, view| MountOperation::Update { tag, view };
        tree.apply(vec![
            MountOperation::Create { tag: 14 },
            update(2, scroll_view(150.0)),
            update(4, view(0.0, 0.0, 100.0, 250.0)),
            update(6, view(0.0, 50.0, 100.0, 50.0)),
            update(8, view(0.0, 100.0, 100.0, 50.0)),
            update(10, view(0.0, 150.0, 100.0, 50.0)),
            update(12, view(0.0, 200.0, 100.0, 50.0)),
            MountOperation::Insert {
                tag: 14,
                parent: 4,
                index: 0,
                view: view(0.0, 0.0, 100.0, 50.0),
            },
        ]);
        tree.scroll_offset(2).unwrap().y
    }

    #[test]
    fn keeps_what_is_visible_in_place() {
        assert_eq!(scroll_after_adding_an_item(60.0, -1.0), 110.0);
        assert_eq!(scroll_after_adding_an_item(0.0, -1.0), 50.0);
        // Close to the start, the new item is shown instead.
        assert_eq!(scroll_after_adding_an_item(10.0, 10.0), 0.0);
        assert_eq!(scroll_after_adding_an_item(11.0, 10.0), 61.0);
    }

    #[test]
    fn stays_as_far_from_the_right() {
        let mut tree = ViewTree::new(ROOT_TAG);
        let scroll_view = |range| {
            let mut view = view(0.0, 0.0, 100.0, 100.0);
            view.scrolling.range.x = range;
            view.scrolling.horizontal = true;
            view.scrolling.is_mirrored = true;
            view.scrolling.keeps_from = 0;
            view
        };
        // It starts there, and one item of 50 after another is on the left.
        insert(&mut tree, 2, ROOT_TAG, 0, scroll_view(50.0));
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 150.0, 100.0));
        insert(&mut tree, 6, 4, 0, view(100.0, 0.0, 50.0, 100.0));
        let scroll = |tree: &ViewTree| tree.scroll_offset(2).unwrap().x;
        assert_eq!(scroll(&tree), 50.0);
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(-20.0, 0.0), None);
        let mut change = |range, item| {
            tree.apply(vec![
                MountOperation::Update {
                    tag: 2,
                    view: scroll_view(range),
                },
                MountOperation::Update {
                    tag: 4,
                    view: view(0.0, 0.0, range + 100.0, 100.0),
                },
                MountOperation::Update {
                    tag: 6,
                    view: view(item, 0.0, 50.0, 100.0),
                },
            ]);
            scroll(&tree)
        };
        // Another item at the end.
        assert_eq!(change(100.0, 150.0), 80.0);
        // And one at the start, which moves the first one along.
        assert_eq!(change(150.0, 150.0), 80.0);
        // There's less than before.
        assert_eq!(change(20.0, 70.0), 0.0);
    }

    #[test]
    fn keeps_items_in_place_that_all_fitted() {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut scroll_view = view(0.0, 0.0, 100.0, 100.0);
        scroll_view.scrolling.keeps_from = 0;
        insert(&mut tree, 2, ROOT_TAG, 0, scroll_view.clone());
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 100.0, 80.0));
        insert(&mut tree, 6, 4, 0, view(0.0, 0.0, 100.0, 80.0));

        scroll_view.scrolling.range.y = 40.0;
        tree.apply(vec![
            MountOperation::Update {
                tag: 2,
                view: scroll_view,
            },
            MountOperation::Update {
                tag: 6,
                view: view(0.0, 60.0, 100.0, 80.0),
            },
        ]);
        assert_eq!(tree.scroll_offset(2), Some(Vec2::new(0.0, 40.0)));
    }
}
