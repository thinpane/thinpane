//! The order that the keyboard and assistive tools go through views in.
//!
//! It's the app's own. Our tree has the views in the order they're drawn in, which differs with a
//! `zIndex`, and without those that React Native leaves out as they show nothing.

use std::collections::HashMap;

use kurbo::Rect;

use super::{View, ViewTree};

/// How far views can overlap that are only next to each other, because of rounding.
const SHARED_EDGE: f64 = 0.5;

/// The place of each view, by tag. It's only found out when something needs it.
#[derive(Default)]
pub(super) struct ReadingOrder(Option<HashMap<i32, usize>>);

impl ReadingOrder {
    pub fn forget(&mut self) {
        self.0 = None;
    }
}

/// A child of a view.
struct Item {
    tag: i32,
    /// Those with more are drawn in front of the others.
    layer: usize,
    /// Where it and what's in it can be touched.
    touchable: Rect,
}

impl Item {
    /// Whether it's in front of some of another.
    fn covers(&self, other: &Self) -> bool {
        let shared = self.touchable.intersect(other.touchable);
        other.layer < self.layer && shared.width().min(shared.height()) > SHARED_EDGE
    }
}

impl ViewTree {
    /// Has to be called before the views are read, with what tells the tags in order.
    pub fn order(&mut self, tags: impl FnOnce() -> Vec<i32>) {
        let places = || tags().into_iter().zip(0..).collect();
        self.reading_order.0.get_or_insert_with(places);
    }

    /// A view's children that aren't hidden, in the order they're read.
    pub(super) fn read_children(&self, parent: &View) -> Vec<i32> {
        let is_shown = |tag: &i32| !self.mounted(*tag).1.hidden;
        let places = self.reading_order.0.as_ref();
        let place = |tag: &i32| places.and_then(|places| places.get(tag));
        if parent.children.is_sorted_by_key(place) {
            return parent.children.iter().copied().filter(is_shown).collect();
        }
        let children = self.children(parent, |_| true).enumerate();
        let items = children.map(|(layer, (tag, extent))| Item {
            tag,
            layer,
            touchable: extent.touchable,
        });
        let mut items: Vec<_> = items.filter(|item| is_shown(&item.tag)).collect();
        items.sort_by_key(|item| place(&item.tag));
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
        let place = waiting.partition_point(|other| other.layer <= next.layer);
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
    use thinpane_runtime::ROOT_TAG;

    use super::super::tests::{insert, view};
    use super::ViewTree;

    /// Reads rows with these names and places from the top, given from back to front. The app
    /// has them in the order of their names.
    fn read(rows: &[(char, f32)]) -> String {
        let mut tree = ViewTree::new(ROOT_TAG);
        for (index, (name, y)) in rows.iter().enumerate() {
            let data = view(0.0, *y, 100.0, 20.0);
            insert(&mut tree, *name as i32 * 2, ROOT_TAG, index, data);
        }
        // Not all are mounted.
        tree.order(|| ('a'..='z').map(|name| name as i32 * 2).collect());
        let read = tree.read_children(&tree.views[&ROOT_TAG]);
        read.into_iter()
            .map(|tag| (tag / 2) as u8 as char)
            .collect()
    }

    #[test]
    fn follows_the_app() {
        assert_eq!(read(&[('a', 0.0), ('b', 20.0)]), "ab");
        assert_eq!(
            read(&[('b', 20.0), ('d', 60.0), ('a', 0.0), ('c', 40.0)]),
            "abcd"
        );
    }

    #[test]
    fn reads_what_covers_others_after_them() {
        let rows = [('b', 0.0), ('c', 20.0), ('d', 40.0), ('e', 60.0)];
        let with = |others: &[_]| read(&[&rows, others].concat());
        // It covers parts of two.
        assert_eq!(with(&[('a', 30.0)]), "bcdae");
        // One covers another, which waits itself.
        assert_eq!(with(&[('f', 25.0), ('a', 30.0)]), "bcdefa");
    }
}
