//! The order that the keyboard and assistive tools go through views in.
//!
//! Views come in the order the app has them in, except for those with a `zIndex`: Fabric has
//! them in the order they're drawn in. Phones don't mind, as they go by where all views are. We
//! do the same with only those, as the app knows better: columns next to each other would mix.

use std::cmp::Ordering;

use kurbo::Rect;
use runtime::ViewData;

use super::{View, ViewTree, placement, size};

/// How far views can overlap that are only next to each other, because of rounding.
const SHARED_EDGE: f64 = 0.5;

/// A child of a view.
struct Item<'a> {
    tag: i32,
    data: &'a ViewData,
    area: Rect,
    /// Where it and what's in it can be touched.
    touchable: Rect,
}

impl Item<'_> {
    /// Whether it's read before another, by where they are. It's the order that Android has.
    fn is_before(&self, other: &Self) -> bool {
        let (a, b) = (self.area, other.area);
        if a.y1 <= b.y0 + SHARED_EDGE {
            return true;
        }
        if a.y0 >= b.y1 - SHARED_EDGE {
            return false;
        }
        let sideways = if self.data.scrolling.is_mirrored {
            b.x1.total_cmp(&a.x1)
        } else {
            a.x0.total_cmp(&b.x0)
        };
        // The larger one may be around the other.
        let order = sideways
            .then(a.y0.total_cmp(&b.y0))
            .then(b.height().total_cmp(&a.height()))
            .then(b.width().total_cmp(&a.width()));
        order == Ordering::Less
    }

    /// Whether it's in front of some of another.
    fn covers(&self, other: &Self) -> bool {
        let shared = self.touchable.intersect(other.touchable);
        other.data.z_index < self.data.z_index && shared.width().min(shared.height()) > SHARED_EDGE
    }
}

impl ViewTree {
    /// A view's children that aren't hidden, in the order they're read.
    pub(super) fn read_children(&self, parent: &View) -> Vec<i32> {
        let is_shown = |tag: &i32| !self.mounted(*tag).1.hidden;
        let has_order = |tag: &i32| self.mounted(*tag).1.z_index == 0;
        let shown = parent.children.iter().copied().filter(is_shown);
        if parent.children.iter().all(has_order) {
            return shown.collect();
        }
        let items = self.children(parent, |_| true).map(|(tag, extent)| {
            let (_, data) = self.mounted(tag);
            Item {
                tag,
                data,
                area: placement(data).transform_rect_bbox(size(data).to_rect()),
                touchable: extent.touchable,
            }
        });
        let shown = items.filter(|item| !item.data.hidden);
        let (mut items, others): (Vec<_>, Vec<_>) = shown.partition(|item| item.data.z_index == 0);
        for item in others {
            let next = items.iter().position(|other| item.is_before(other));
            items.insert(next.unwrap_or(items.len()), item);
        }
        after_covered(items)
    }
}

/// Moves those that cover others after them. AccessKit takes those that come later for in front
/// of the others, to find what's at a point.
fn after_covered(items: Vec<Item>) -> Vec<i32> {
    let mut read = Vec::new();
    // From back to front, as one can cover another that waits.
    let mut waiting: Vec<Item> = Vec::new();
    let mut later = items.into_iter();
    while let Some(next) = later.next() {
        let place = waiting.partition_point(|other| other.data.z_index <= next.data.z_index);
        waiting.insert(place, next);
        for item in std::mem::take(&mut waiting) {
            let mut after = waiting.iter().chain(later.as_slice());
            if after.any(|other| item.covers(other)) {
                waiting.push(item);
            } else {
                read.push(item.tag);
            }
        }
    }
    read
}

#[cfg(test)]
mod tests {
    use runtime::ROOT_TAG;

    use super::super::tests::{insert, view};
    use super::*;

    /// Reads views with these names, areas and `zIndex`. They're mounted like Fabric does.
    fn read(views: &[(char, [f32; 4], i32)], is_mirrored: bool) -> String {
        let mut views = views.to_vec();
        views.sort_by_key(|(.., z_index)| *z_index);
        let mut tree = ViewTree::new(ROOT_TAG);
        for (index, (name, [x, y, width, height], z_index)) in views.into_iter().enumerate() {
            let mut data = view(x, y, width, height);
            data.z_index = z_index;
            data.scrolling.is_mirrored = is_mirrored;
            insert(&mut tree, name as i32 * 2, ROOT_TAG, index, data);
        }
        let read = tree.read_children(&tree.views[&ROOT_TAG]);
        read.into_iter()
            .map(|tag| (tag / 2) as u8 as char)
            .collect()
    }

    fn row(name: char, y: f32, z_index: i32) -> (char, [f32; 4], i32) {
        (name, [0.0, y, 100.0, 20.0], z_index)
    }

    #[test]
    fn puts_what_is_raised_in_its_place() {
        let rows = [
            row('a', 0.0, 5),
            row('b', 20.0, 0),
            row('c', 40.0, 1),
            row('d', 60.0, 0),
        ];
        assert_eq!(read(&rows, false), "abcd");
        // What's behind the others too.
        assert_eq!(
            read(
                &[row('a', 0.0, 0), row('b', 20.0, -1), row('c', 40.0, 0)],
                false
            ),
            "abc"
        );
    }

    #[test]
    fn goes_sideways_in_a_row() {
        let tab = |name, x: f32, z_index| (name, [x, 0.0, 20.0, 20.0], z_index);
        let tabs = [tab('a', 0.0, 0), tab('b', 20.0, 1), tab('c', 40.0, 0)];
        assert_eq!(read(&tabs, false), "abc");
        let tabs = [tab('a', 40.0, 0), tab('b', 20.0, 1), tab('c', 0.0, 0)];
        assert_eq!(read(&tabs, true), "abc");
    }

    #[test]
    fn keeps_the_order_of_the_app() {
        // Two columns, below a header.
        let columns = [
            ('a', [0.0, 0.0, 200.0, 20.0], 1),
            row('b', 20.0, 0),
            row('c', 40.0, 0),
            ('d', [100.0, 20.0, 100.0, 20.0], 0),
            ('e', [100.0, 40.0, 100.0, 20.0], 0),
        ];
        assert_eq!(read(&columns, false), "abcde");
    }

    #[test]
    fn reads_what_covers_others_after_them() {
        let rows = [
            row('b', 0.0, 0),
            row('c', 20.0, 0),
            row('d', 40.0, 0),
            row('e', 60.0, 0),
        ];
        let with = |others: &[_]| read(&[&rows, others].concat(), false);
        // It covers parts of two.
        assert_eq!(with(&[row('a', 30.0, 1)]), "bcdae");
        // One covers the other, which waits itself.
        assert_eq!(
            with(&[row('a', 30.0, 2), row('f', 10.0, 1), row('g', 45.0, 1)]),
            "bcfdega"
        );
    }
}
