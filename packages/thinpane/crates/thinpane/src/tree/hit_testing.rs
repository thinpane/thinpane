//! Finds the views at a point.

use kurbo::{Affine, Point, Shape};
use thinpane_native::Input;
use thinpane_runtime::{Cursor, PointerEvents};

use super::{Extent, Text, View, ViewTree, component_input::to_cursor, placement};
use crate::boxes;

/// A view that can be touched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub tag: i32,
    /// What it is in the view, if a component of the app draws that and says so.
    pub part: Option<i32>,
    /// From the window's coordinates to its own.
    pub from_window: Affine,
    /// That of the part of its text at the point, its own, or that of the nearest text or view
    /// around it that has one.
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

impl Text {
    /// Of the part at a point in the view, if it has one of its own.
    fn cursor_at(&self, point: Point) -> Option<Cursor> {
        if self.cursors.is_empty() {
            return None;
        }
        let point = point - self.origin;
        let view_at = || {
            let mut views = self.layout.views();
            views.find_map(|(run, frame)| frame.contains(point).then_some(run))
        };
        let run = self.layout.run_at(point).or_else(view_at)?;
        let cursor = self.cursors.iter().find(|cursor| cursor.run == run)?;
        Some(cursor.cursor)
    }
}

impl ViewTree {
    /// The frontmost view that can be touched at a point in the window.
    pub fn hit_test(&self, point: Point) -> Option<Target> {
        let (from_window, cursor) = (Affine::IDENTITY, Cursor::Auto);
        match self.front_modal() {
            Some(modal) => self.hit_test_view(modal, point, from_window, cursor),
            None => self.hit_test_children(&self.views[&self.root], point, from_window, cursor),
        }
    }

    /// The nearest view around a point in the window that files can be dropped on.
    pub fn drop_target(&self, point: Point) -> Option<i32> {
        let mut tag = self.hit_test(point)?.tag;
        loop {
            let view = self.views.get(&tag)?;
            if view.data.as_ref().is_some_and(|data| data.accepts_drops) {
                return Some(tag);
            }
            // What a modal is in is behind it.
            tag = view.parent.filter(|_| !self.is_modal(tag))?;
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
        let chosen = view.app_input().and_then(Input::mouse_cursor);
        let cursor = chosen.map_or(cursor, to_cursor);
        let nested = view.text.as_ref().and_then(|text| text.cursor_at(local));
        let cursor = nested.unwrap_or(cursor);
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

#[cfg(test)]
mod tests {
    use thinpane_runtime::{CornerRadius, Transform};

    use super::super::tests::{data, family, hit};
    use super::*;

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
    fn finds_what_files_can_be_dropped_on() {
        let mut tree = family();
        let target = |tree: &ViewTree| tree.drop_target(Point::new(35.0, 15.0));
        assert_eq!(target(&tree), None);
        data(&mut tree, 2).accepts_drops = true;
        assert_eq!(target(&tree), Some(2));
        data(&mut tree, 6).accepts_drops = true;
        assert_eq!(target(&tree), Some(6));
        data(&mut tree, 6).pointer_events = PointerEvents::None;
        assert_eq!(target(&tree), Some(2));
        assert_eq!(tree.drop_target(Point::new(5.0, 5.0)), None);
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
}
