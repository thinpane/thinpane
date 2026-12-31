//! Keeps what's visible in place while the content of a view changes.

use thinpane_runtime::{Scrolling, ViewData};

use super::{View, ViewTree, scrolling::Along};

/// What was in a view before its content changed.
#[derive(Default)]
pub(super) struct Kept {
    /// How far it could scroll to the side.
    range: f64,
    /// The item that stays in place, and where it was.
    item: Option<(i32, f64)>,
}

/// Where an item is in the content, from where that starts.
fn item_start(scrolling: &Scrolling, content: &ViewData, item: &ViewData) -> f64 {
    let frame = &item.frame;
    let start = match (scrolling.horizontal, scrolling.is_mirrored) {
        (true, true) => content.frame.width - (frame.x + frame.width),
        (true, false) => frame.x,
        (false, _) => frame.y,
    };
    start.into()
}

impl ViewTree {
    /// What should stay in place in a view while its content changes.
    pub(super) fn kept(&self, tag: i32) -> Kept {
        let data = self.views[&tag].data.as_ref();
        Kept {
            range: data.map_or(0.0, |data| data.scrolling.range.x.into()),
            item: self.kept_item(tag),
        }
    }

    /// The item that a view should keep in place, and where that is: the first one that's at
    /// least partly visible.
    fn kept_item(&self, tag: i32) -> Option<(i32, f64)> {
        let view = &self.views[&tag];
        let scrolling = &view.data.as_ref()?.scrolling;
        let from = usize::try_from(scrolling.keeps_from).ok()?;
        let content = self.views.get(view.children.first()?)?;
        let items: Vec<_> = content
            .children
            .get(from..)?
            .iter()
            .map(|&tag| {
                let (_, data) = self.mounted(tag);
                let start = item_start(scrolling, content.data.as_ref()?, data);
                let length = if scrolling.horizontal {
                    data.frame.width
                } else {
                    data.frame.height
                };
                Some((tag, start, start + f64::from(length)))
            })
            .collect::<Option<_>>()?;
        let scrolled = Along::new(scrolling).position(view.scroll);
        // LegendList moves an item without a size, far away, by as much as the content
        // should move. React Native has the same exception.
        if let Some(&(tag, start, end)) = items.first()
            && end > scrolled
            && let frame = &self.mounted(tag).1.frame
            && frame.width == 0.0
            && frame.height == 0.0
        {
            return Some((tag, start));
        }
        // With `zIndex`, the order isn't that of their positions.
        let (tag, start, _) = items
            .iter()
            .filter(|(_, _, end)| *end > scrolled)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .or(items.last())?;
        Some((*tag, *start))
    }

    /// Moves the content along with an item, and back when there's less of it. What starts on
    /// the right stays as far from there.
    pub(super) fn keep_scroll(&mut self, tag: i32, kept: &Kept) {
        let Some(View {
            data: Some(data),
            scroll,
            children,
            ..
        }) = self.views.get(&tag)
        else {
            return;
        };
        let scrolling = &data.scrolling;
        let mut to = *scroll;
        if scrolling.is_mirrored {
            to.x += f64::from(scrolling.range.x) - kept.range;
        }
        if let Some((item, start)) = kept.item
            && let Some(View {
                data: Some(item),
                parent: Some(parent),
                ..
            }) = self.views.get(&item)
            && children.first() == Some(parent)
            && let Some(content) = &self.views[parent].data
        {
            let along = Along::new(scrolling);
            let from = along.position(to);
            let moved = item_start(scrolling, content, item) - start;
            if moved != 0.0 {
                let follows = from <= scrolling.follows_within.into();
                to = along.put(to, if follows { 0.0 } else { from + moved });
            }
        }
        let moved = to - *scroll;
        if self.place(tag, to)
            && let Some(at) = self.position(tag)
            && let Some(glide) = self.scrolling.glides.get_mut(&tag)
        {
            glide.follow_content(moved, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use kurbo::{Point, Vec2};
    use thinpane_runtime::{MountOperation, ROOT_TAG};

    use super::super::tests::{insert, view};
    use super::*;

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
    fn follows_an_item_without_a_size() {
        let mut tree = ViewTree::new(ROOT_TAG);
        let scroll_view = |range| {
            let mut view = view(0.0, 0.0, 100.0, 100.0);
            view.scrolling.range.y = range;
            view.scrolling.keeps_from = 0;
            view
        };
        insert(&mut tree, 2, ROOT_TAG, 0, scroll_view(900.0));
        insert(&mut tree, 4, 2, 0, view(0.0, 0.0, 100.0, 1000.0));
        insert(&mut tree, 6, 4, 0, view(0.0, 10_000.0, 0.0, 0.0));
        insert(&mut tree, 8, 4, 1, view(0.0, 0.0, 100.0, 1000.0));
        tree.scroll(Point::new(50.0, 50.0), Vec2::new(0.0, 60.0), None);

        // The other item stays where it is, as when a list uses it for another row.
        let update = |tag, view| MountOperation::Update { tag, view };
        tree.apply(vec![
            update(2, scroll_view(1400.0)),
            update(4, view(0.0, 0.0, 100.0, 1500.0)),
            update(6, view(0.0, 10_500.0, 0.0, 0.0)),
        ]);
        assert_eq!(tree.scroll_offset(2), Some(Vec2::new(0.0, 560.0)));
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
