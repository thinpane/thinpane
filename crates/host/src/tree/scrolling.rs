//! Scrolling, at once or over a few frames.

use std::{
    mem,
    time::{Duration, Instant},
};

use kurbo::{Point, Vec2};

use super::{View, ViewTree, linear, placement, size};

/// How long it takes when the user turns the wheel or presses a key, and when the app
/// asks for it.
pub const QUICK: Duration = Duration::from_millis(120);
pub(super) const CALM: Duration = Duration::from_millis(300);

/// A view that's on its way somewhere.
pub(super) struct Glide {
    from: Vec2,
    /// It can be further than the view can scroll, whose content may still grow.
    to: Vec2,
    start: Instant,
    duration: Duration,
    /// Where it was put last.
    at: Vec2,
}

impl Glide {
    /// Where it is at a time, and whether that's the end.
    fn step(&self, now: Instant, range: Vec2) -> (Vec2, bool) {
        let to = clamp(self.to, range);
        let passed = now.saturating_duration_since(self.start);
        let progress = passed.div_duration_f64(self.duration).min(1.0);
        if progress == 1.0 {
            return (to, true);
        }
        // It starts at once and slows down.
        let left = (1.0 - progress).powi(3);
        (to + (self.from - to) * left, false)
    }
}

pub(super) fn clamp(offset: Vec2, range: Vec2) -> Vec2 {
    Vec2::new(offset.x.clamp(0.0, range.x), offset.y.clamp(0.0, range.y))
}

impl ViewTree {
    /// The first item that's at least partly visible in a view that should keep
    /// it in place, and where that is in the content.
    pub(super) fn kept_item(&self, tag: i32) -> Option<(i32, Vec2)> {
        let view = &self.views[&tag];
        let data = view.data.as_ref()?;
        let from = usize::try_from(data.scrolling.keeps_from).ok()?;
        let along = |vector: Vec2| {
            if data.scrolling.horizontal {
                vector.x
            } else {
                vector.y
            }
        };
        let content = self.views.get(view.children.first()?)?;
        let items: Vec<_> = content
            .children
            .get(from..)?
            .iter()
            .map(|&tag| {
                let (_, data) = self.mounted(tag);
                let start = Vec2::new(data.frame.x.into(), data.frame.y.into());
                (tag, start, along(start + size(data).to_vec2()))
            })
            .collect();
        // With `zIndex`, the order isn't that of their positions.
        let (tag, start, _) = items
            .iter()
            .filter(|(_, _, end)| *end > along(view.scroll))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .or(items.last())?;
        Some((*tag, *start))
    }

    /// Moves the content along with an item, and back when there's less of it.
    pub(super) fn keep_scroll(&mut self, tag: i32, item: Option<(i32, Vec2)>) {
        let Some(View {
            data: Some(data),
            scroll,
            children,
            ..
        }) = self.views.get(&tag)
        else {
            return;
        };
        let mut to = *scroll;
        if let Some((item, start)) = item
            && let Some(View {
                data: Some(item),
                parent,
                ..
            }) = self.views.get(&item)
            && *parent == children.first().copied()
        {
            let moved = Vec2::new(item.frame.x.into(), item.frame.y.into()) - start;
            let is_near_start = |scroll: f64| scroll <= data.scrolling.follows_within.into();
            if data.scrolling.horizontal {
                let follows = moved.x != 0.0 && is_near_start(to.x);
                to.x = if follows { 0.0 } else { to.x + moved.x };
            } else {
                let follows = moved.y != 0.0 && is_near_start(to.y);
                to.y = if follows { 0.0 } else { to.y + moved.y };
            }
        }
        let moved = to - *scroll;
        if self.place(tag, to)
            && let Some(at) = self.position(tag)
            && let Some(glide) = self.glides.get_mut(&tag)
        {
            // It goes to the same part of the content.
            glide.from += moved;
            glide.to += moved;
            glide.at = at;
        }
    }

    /// How far a view or the text in it can scroll.
    pub(super) fn scroll_range(&self, tag: i32) -> Option<Vec2> {
        let view = self.views.get(&tag)?;
        if let Some(field) = &view.input {
            return Some(field.scroll_range());
        }
        let range = view.data.as_ref()?.scrolling.range;
        Some(Vec2::new(range.x.into(), range.y.into()))
    }

    /// How far it's scrolled.
    fn position(&self, tag: i32) -> Option<Vec2> {
        let view = self.views.get(&tag)?;
        Some(
            view.input
                .as_ref()
                .map_or(view.scroll, |field| field.scroll()),
        )
    }

    /// Where it's on its way to, or else where it is.
    pub(super) fn destination(&self, tag: i32) -> Option<Vec2> {
        match self.glides.get(&tag) {
            Some(glide) => Some(clamp(glide.to, self.scroll_range(tag)?)),
            None => self.position(tag),
        }
    }

    /// Scrolls as close to an offset as a view can. Returns whether that moved it.
    pub(super) fn scroll_to(&mut self, tag: i32, offset: Vec2) -> bool {
        self.stop_glide(tag);
        self.place(tag, offset)
    }

    /// Does it over a few frames, unless the user doesn't want that. Returns whether it goes
    /// anywhere.
    pub(super) fn glide_to(
        &mut self,
        tag: i32,
        offset: Vec2,
        duration: Duration,
        start: Instant,
    ) -> bool {
        let Some((from, range)) = self.position(tag).zip(self.scroll_range(tag)) else {
            return false;
        };
        if clamp(offset, range) == from {
            self.stop_glide(tag);
            return false;
        }
        let duration = if self.reduces_motion {
            Duration::ZERO
        } else {
            duration
        };
        let glide = Glide {
            from,
            to: offset,
            start,
            duration,
            at: from,
        };
        self.glides.insert(tag, glide);
        true
    }

    fn stop_glide(&mut self, tag: i32) {
        if self.glides.remove(&tag).is_some() {
            self.arrived.push(tag);
        }
    }

    /// Has to be called before each frame. Returns whether another one is needed.
    pub fn move_glides(&mut self, now: Instant) -> bool {
        for (tag, mut glide) in mem::take(&mut self.glides) {
            let Some((position, range)) = self.position(tag).zip(self.scroll_range(tag)) else {
                continue;
            };
            // Something else can move the text in a field, like typing.
            let mut is_done = position != glide.at;
            if !is_done {
                let to;
                (to, is_done) = glide.step(now, range);
                self.place(tag, to);
                glide.at = self.position(tag).unwrap_or(to);
            }
            if is_done {
                self.arrived.push(tag);
            } else {
                self.glides.insert(tag, glide);
            }
        }
        !self.glides.is_empty()
    }

    /// Those that got where they were going since the last call, or stopped before.
    pub fn take_arrived(&mut self) -> Vec<i32> {
        mem::take(&mut self.arrived)
    }

    fn place(&mut self, tag: i32, offset: Vec2) -> bool {
        let Some(range) = self.scroll_range(tag) else {
            return false;
        };
        let to = clamp(offset, range);
        if let Some(field) = self.field_mut(tag) {
            let from = field.scroll();
            field.scroll_by(to - from);
            return field.scroll() != from;
        }
        let moved = mem::replace(&mut self.view_mut(tag).scroll, to) != to;
        if moved {
            self.forget_extent(tag);
            self.scrolled.insert(tag);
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
            let from = if start.is_some() {
                self.destination(tag)
            } else {
                self.position(tag)
            };
            if view.input.is_some() || data.scrolling.enabled {
                let from = from.unwrap_or_default();
                let wanted = from + (from_window * delta.to_point()).to_vec2();
                let to = clamp(wanted, self.scroll_range(tag).unwrap_or_default());
                if to != from {
                    match start {
                        Some(start) => {
                            self.glide_to(tag, to, QUICK, start);
                        }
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

    /// How far a view is scrolled, if it's still there.
    pub fn scroll_offset(&self, tag: i32) -> Option<Vec2> {
        Some(self.views.get(&tag)?.scroll)
    }

    /// The views that were scrolled since the last call, and how far they are.
    pub fn take_scrolled(&mut self) -> Vec<(i32, Vec2)> {
        mem::take(&mut self.scrolled)
            .into_iter()
            .filter_map(|tag| Some((tag, self.scroll_offset(tag)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use runtime::{MountOperation, Offset, ROOT_TAG};

    use super::super::tests::{insert, view};
    use super::*;

    const TAG: i32 = 2;
    const POINT: Point = Point::new(50.0, 50.0);

    /// A view that can scroll by 200.
    fn scroll_view() -> ViewTree {
        let mut tree = ViewTree::new();
        let mut data = view(0.0, 0.0, 100.0, 100.0);
        data.scrolling.range = Offset { x: 0.0, y: 200.0 };
        insert(&mut tree, TAG, ROOT_TAG, 0, data);
        tree
    }

    fn scroll(tree: &ViewTree) -> f64 {
        tree.views[&TAG].scroll.y
    }

    #[test]
    fn glides_to_the_sum_of_what_was_asked() {
        let start = Instant::now();
        let mut tree = scroll_view();
        let wheel = Vec2::new(0.0, 50.0);
        assert_eq!(tree.scroll(POINT, wheel, Some(start)), Some(TAG));
        assert_eq!(scroll(&tree), 0.0);
        assert!(tree.move_glides(start + QUICK / 2));
        assert_eq!(scroll(&tree), 43.75);
        tree.scroll(POINT, wheel, Some(start + QUICK / 2));
        assert!(tree.move_glides(start + QUICK));
        assert!(scroll(&tree) > 90.0);
        assert!(tree.take_arrived().is_empty());
        assert!(!tree.move_glides(start + QUICK * 2));
        assert_eq!(scroll(&tree), 100.0);
        assert_eq!(tree.take_arrived(), [TAG]);

        // Nothing is left to scroll once it's on its way to the end.
        tree.scroll(POINT, wheel * 3.0, Some(start));
        assert_eq!(tree.scroll(POINT, wheel, Some(start)), None);

        // A finger takes over.
        tree.move_glides(start + QUICK / 2);
        let halfway = scroll(&tree);
        tree.scroll(POINT, Vec2::new(0.0, -10.0), None);
        assert!(!tree.move_glides(start + QUICK));
        assert_eq!(scroll(&tree), halfway - 10.0);
        assert_eq!(tree.take_arrived(), [TAG]);
    }

    #[test]
    fn glides_when_the_app_says_so() {
        let mut tree = scroll_view();
        let to_end = |animated| MountOperation::ScrollToEnd { tag: TAG, animated };
        tree.apply(vec![to_end(true)]);
        tree.move_glides(Instant::now());
        assert!(scroll(&tree) < 200.0);
        // It's further away once there's more.
        let mut data = tree.views[&TAG].data.clone().unwrap();
        data.scrolling.range.y = 300.0;
        tree.apply(vec![MountOperation::Update {
            tag: TAG,
            view: data,
        }]);
        assert!(!tree.move_glides(Instant::now() + CALM));
        assert_eq!(scroll(&tree), 300.0);

        let to_start = |animated| MountOperation::ScrollTo {
            tag: TAG,
            offset: Offset { x: 0.0, y: 0.0 },
            animated,
        };
        tree.apply(vec![to_start(true), to_start(false)]);
        assert_eq!(scroll(&tree), 0.0);
        assert!(!tree.move_glides(Instant::now()));
        assert_eq!(tree.take_arrived(), [TAG, TAG]);

        tree.reduces_motion = true;
        tree.apply(vec![to_end(true)]);
        assert!(!tree.move_glides(Instant::now()));
        assert_eq!(scroll(&tree), 300.0);
        assert_eq!(tree.take_arrived(), [TAG]);
    }
}
