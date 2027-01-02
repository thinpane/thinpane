//! How far the views are scrolled.

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    time::Instant,
};

use kurbo::{Affine, Point, Vec2};
use thinpane_native::Input;
use thinpane_runtime::Scrolling;

use super::{
    ViewTree,
    gliding::{Glide, LastSwipe},
    linear, placement,
    snapping::Turn,
};

/// What scrolls in a window, or did.
#[derive(Default)]
pub(super) struct ScrollState {
    /// Those whose scroll offset may change with their content.
    pub(super) scrollable: BTreeSet<i32>,
    /// Which were scrolled since the app was told.
    pub(super) scrolled: BTreeSet<i32>,
    /// Those that are on their way somewhere.
    pub(super) glides: BTreeMap<i32, Glide>,
    /// The last swipe that each view went on after, even if it has stopped.
    pub(super) last_swipes: BTreeMap<i32, LastSwipe>,
    /// Those that aren't any more since the app was told.
    pub(super) arrived: Vec<i32>,
    /// Since when the mouse scrolls something by selecting past its edge, and when it last did.
    pub(super) selected: Option<(Instant, Instant)>,
    /// The last use of the wheel on a view that snaps.
    pub(super) turn: Option<Turn>,
}

impl ScrollState {
    /// Has to be called when a view is gone.
    pub(super) fn remove(&mut self, tag: i32) {
        self.scrollable.remove(&tag);
        self.glides.remove(&tag);
        self.last_swipes.remove(&tag);
    }
}

/// It has arrived when it's closer than this, in logical pixels.
pub(super) const CLOSE: f64 = 0.5;

pub(super) fn delta_in(from_window: Affine, delta: Vec2) -> Vec2 {
    (from_window * delta.to_point()).to_vec2()
}

pub(super) fn clamp(offset: Vec2, range: Vec2) -> Vec2 {
    Vec2::new(offset.x.clamp(0.0, range.x), offset.y.clamp(0.0, range.y))
}

/// The direction that a view scrolls, from where it starts.
pub(super) struct Along {
    is_horizontal: bool,
    /// Where that is, if it's on the right.
    right: Option<f64>,
}

impl Along {
    pub(super) fn new(scrolling: &Scrolling) -> Self {
        let is_horizontal = scrolling.horizontal;
        Self {
            is_horizontal,
            right: (is_horizontal && scrolling.is_mirrored).then(|| scrolling.range.x.into()),
        }
    }

    /// How far a view is from the start at an offset.
    pub(super) fn position(&self, offset: Vec2) -> f64 {
        self.right.unwrap_or_default() + self.distance(offset)
    }

    /// How much further something goes from there.
    pub(super) fn distance(&self, delta: Vec2) -> f64 {
        match (self.is_horizontal, self.right) {
            (true, Some(_)) => -delta.x,
            (true, None) => delta.x,
            (false, _) => delta.y,
        }
    }

    /// Changes an offset to be this far from the start.
    pub(super) fn put(&self, offset: Vec2, position: f64) -> Vec2 {
        if self.is_horizontal {
            let x = self.right.map_or(position, |right| right - position);
            Vec2::new(x, offset.y)
        } else {
            Vec2::new(offset.x, position)
        }
    }
}

impl ViewTree {
    /// How far a view or the text in it can scroll.
    pub(super) fn scroll_range(&self, tag: i32) -> Option<Vec2> {
        let view = self.views.get(&tag)?;
        if let Some(field) = &view.input {
            return Some(field.scroll_range());
        }
        if let Some(scroll) = view.app_input().and_then(Input::scroll) {
            return Some(scroll.range);
        }
        let range = view.data.as_ref()?.scrolling.range;
        Some(Vec2::new(range.x.into(), range.y.into()))
    }

    /// How far it's scrolled.
    pub(super) fn position(&self, tag: i32) -> Option<Vec2> {
        let view = self.views.get(&tag)?;
        if let Some(scroll) = view.app_input().and_then(Input::scroll) {
            return Some(scroll.offset);
        }
        Some(
            view.input
                .as_ref()
                .map_or(view.scroll, |field| field.scroll()),
        )
    }

    /// Scrolls as close to an offset as a view can. Returns whether that moved it.
    pub(super) fn scroll_to(&mut self, tag: i32, offset: Vec2) -> bool {
        self.stop_glide(tag);
        self.place(tag, offset)
    }

    pub(super) fn place(&mut self, tag: i32, offset: Vec2) -> bool {
        let Some(range) = self.scroll_range(tag) else {
            return false;
        };
        let to = clamp(offset, range);
        if let Some(field) = self.field_mut(tag) {
            let from = field.scroll();
            field.scroll_by(to - from);
            return field.scroll() != from;
        }
        if let Some(input) = self.input(tag)
            && let Some(before) = input.scroll()
        {
            if before.offset == to {
                return false;
            }
            input.scroll_to(to);
            self.forget_drawing(tag);
            return true;
        }
        let moved = mem::replace(&mut self.view_mut(tag).scroll, to) != to;
        if moved {
            self.forget_extent(tag);
            self.scrolling.scrolled.insert(tag);
        }
        moved
    }

    /// Scrolls what's at a point in the window: at once, or quickly from a time on. What a
    /// view can't scroll any further, the one around it does. Returns the innermost that
    /// moves.
    pub fn scroll(&mut self, point: Point, mut delta: Vec2, start: Option<Instant>) -> Option<i32> {
        let target = self.hit_test(point)?;
        let mut from_window = linear(target.from_window);
        let mut moved = None;
        let mut next = Some(target.tag);
        while let Some(tag) = next {
            let view = &self.views[&tag];
            let Some(data) = &view.data else {
                break;
            };
            let to_parent = linear(placement(data));
            next = view.parent;
            let position = match start {
                Some(start) => self.turned_from(tag, delta_in(from_window, delta), start),
                None => self.position(tag).map(|from| (from, from)),
            };
            if Self::is_usable(view, data) {
                let (origin, from) = position.unwrap_or_default();
                let wanted = from + delta_in(from_window, delta);
                let to = clamp(wanted, self.scroll_range(tag).unwrap_or_default());
                if to != from {
                    match start {
                        Some(start) => self.turn_to(tag, origin, to, start),
                        None => {
                            self.scroll_to(tag, to);
                        }
                    }
                    self.bars.show(tag);
                    moved = moved.or(Some(tag));
                    delta = (from_window.inverse() * (wanted - to).to_point()).to_vec2();
                }
            }
            from_window = to_parent * from_window;
        }
        moved
    }

    /// The innermost view that a finger can scroll by a distance in the window, starting at
    /// the one it's on. There's none if that's in a view that wants fingers for itself.
    pub fn find_scrollable(&self, tag: i32, delta: Vec2, blocker: Option<i32>) -> Option<i32> {
        let mut found = None;
        let mut next = Some(tag);
        while let Some(tag) = next {
            if next == blocker {
                return None;
            }
            let view = self.views.get(&tag)?;
            if found.is_none()
                && let Some(data) = &view.data
                && Self::is_usable(view, data)
                && let Some(delta) = self.delta_inside(tag, delta)
                && let Some((from, range)) = self.position(tag).zip(self.scroll_range(tag))
                && (clamp(from + delta, range) - from).hypot() >= CLOSE
            {
                found = Some(tag);
            }
            next = view.parent;
        }
        found
    }

    /// The innermost view at a point in the window that can be pulled down to refresh it.
    pub fn find_pullable(&self, point: Point) -> Option<i32> {
        let mut next = self.hit_test(point).map(|target| target.tag);
        while let Some(tag) = next {
            let view = self.views.get(&tag)?;
            if view.data.as_ref().is_some_and(|data| data.can_be_pulled) {
                return Some(tag);
            }
            next = view.parent;
        }
        None
    }

    /// Scrolls a view by a distance in the window that a finger moved.
    pub fn drag(&mut self, tag: i32, delta: Vec2) {
        if let Some(delta) = self.delta_inside(tag, delta)
            && let Some(from) = self.position(tag)
        {
            self.scroll_to(tag, from + delta);
            self.bars.show(tag);
        }
    }

    /// The same distance in a view's own coordinates, if it's still there.
    pub(super) fn delta_inside(&self, tag: i32, delta: Vec2) -> Option<Vec2> {
        self.views.get(&tag)?.data.as_ref()?;
        let to_window = linear(self.to_window(tag));
        // A view scaled down to nothing has none.
        (to_window.determinant() != 0.0).then(|| delta_in(to_window.inverse(), delta))
    }

    /// How far a view is scrolled, if it's still there.
    pub fn scroll_offset(&self, tag: i32) -> Option<Vec2> {
        Some(self.views.get(&tag)?.scroll)
    }

    /// The views that were scrolled since the last call, and how far they are.
    pub fn take_scrolled(&mut self) -> Vec<(i32, Vec2)> {
        mem::take(&mut self.scrolling.scrolled)
            .into_iter()
            .filter_map(|tag| Some((tag, self.scroll_offset(tag)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use thinpane_runtime::{MountOperation, Offset};

    use super::super::tests::{data, hit, nested_scroll_views};
    use super::*;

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
}
