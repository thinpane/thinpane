//! Views that only stop at some places, like pages.

use std::time::{Duration, Instant};

use kurbo::Vec2;
use thinpane_runtime::Snapping;

use super::{
    ViewTree,
    gliding::{CALM, QUICK},
    scrolling::{Along, CLOSE, clamp},
};

/// How long a wheel can pause until turning it is about the next place again.
const PAUSE: Duration = Duration::from_millis(200);

/// Clicks of a wheel that belong together. Each counts for as far as it would scroll, so
/// that a few don't go through as many pages.
pub(super) struct Turn {
    tag: i32,
    /// Where the view was going before.
    from: Vec2,
    /// Where it would go if it didn't snap.
    wanted: Vec2,
    /// Where it goes.
    to: Vec2,
    time: Instant,
}

/// Where a view stops in the direction it scrolls.
struct Places<'a> {
    snapping: &'a Snapping,
    /// How far it can scroll.
    range: f64,
}

impl Places<'_> {
    /// The first and the last offset, or what's further out if it doesn't scroll freely
    /// there.
    fn bounds(&self) -> (f64, f64) {
        let offsets = || {
            self.snapping
                .offsets
                .iter()
                .map(|offset| f64::from(*offset))
        };
        let mut bounds = (0.0, self.range);
        if self.snapping.is_free_before {
            bounds.0 = offsets().fold(self.range, f64::min).max(0.0);
        }
        if self.snapping.is_free_after {
            bounds.1 = offsets().fold(0.0, f64::max).min(self.range);
        }
        bounds
    }

    /// The first place from an offset on, forwards or backwards. That's the offset itself
    /// where it scrolls freely.
    fn next(&self, offset: f64, is_forwards: bool) -> f64 {
        let (first, last) = self.bounds();
        if offset < first && self.snapping.is_free_before
            || offset > last && self.snapping.is_free_after
        {
            return offset;
        }
        // Computing them isn't exact.
        const ERROR: f64 = 0.01;
        let interval = f64::from(self.snapping.interval);
        let next = if interval > 0.0 {
            let shift = f64::from(self.snapping.shift);
            let index = (offset + shift) / interval;
            let error = ERROR / interval;
            let index = if is_forwards {
                (index - error).ceil()
            } else {
                (index + error).floor()
            };
            index * interval - shift
        } else {
            let offsets = self
                .snapping
                .offsets
                .iter()
                .map(|offset| f64::from(*offset));
            if is_forwards {
                offsets
                    .filter(|place| *place >= offset - ERROR)
                    .fold(last, f64::min)
            } else {
                offsets
                    .filter(|place| *place <= offset + ERROR)
                    .fold(first, f64::max)
            }
        };
        next.clamp(first, last)
    }

    fn nearest(&self, offset: f64) -> f64 {
        let (before, after) = (self.next(offset, false), self.next(offset, true));
        if offset - before < after - offset {
            before
        } else {
            after
        }
    }

    /// Where it stops on the way to where it scrolls freely, or else that itself.
    fn stop_at_bounds(&self, from: f64, to: f64) -> f64 {
        let (first, last) = self.bounds();
        if from < last && to > last {
            last
        } else if from > first && to < first {
            first
        } else {
            to
        }
    }

    /// The furthest place on the way to an offset, but at least the next one.
    fn on_the_way(&self, from: f64, to: f64) -> f64 {
        let is_forwards = to > from;
        let to = self.stop_at_bounds(from, to);
        let place = self.next(to, !is_forwards);
        let distance = if is_forwards {
            place - from
        } else {
            from - place
        };
        if distance > CLOSE {
            return place;
        }
        let beyond = if is_forwards { CLOSE } else { -CLOSE };
        self.next(from + beyond, is_forwards)
    }

    /// Where it stops after a swipe that would go to an offset.
    fn after_throw(&self, from: f64, to: f64, velocity: f64) -> f64 {
        if velocity == 0.0 {
            return self.nearest(from);
        }
        let to = if self.snapping.one_at_a_time {
            from
        } else {
            self.stop_at_bounds(from, to)
        };
        self.next(to.clamp(0.0, self.range), velocity > 0.0)
    }
}

impl ViewTree {
    /// Changes an offset in the direction that a view scrolls, if it snaps.
    fn snap(
        &self,
        tag: i32,
        offset: Vec2,
        change: impl FnOnce(&Places, &Along) -> f64,
    ) -> Option<Vec2> {
        let data = self.views.get(&tag)?.data.as_ref()?;
        let range = self.scroll_range(tag)?;
        let snapping = &data.snapping;
        if snapping.interval <= 0.0 && snapping.offsets.is_empty() {
            return None;
        }
        let range = if data.scrolling.horizontal {
            range.x
        } else {
            range.y
        };
        let along = Along::new(&data.scrolling);
        let to = change(&Places { snapping, range }, &along);
        Some(along.put(offset, to))
    }

    pub(super) fn nearest_snap(&self, tag: i32) -> Option<Vec2> {
        let from = self.scroll_offset(tag)?;
        self.snap(tag, from, |places, along| {
            places.nearest(along.position(from))
        })
    }

    /// Where a view that snaps stops after a swipe.
    pub(super) fn snap_after_throw(
        &self,
        tag: i32,
        from: Vec2,
        to: Vec2,
        velocity: Vec2,
    ) -> Option<Vec2> {
        let end = clamp(to, self.scroll_range(tag)?);
        self.snap(tag, end, |places, along| {
            places.after_throw(
                along.position(from),
                along.position(to),
                along.distance(velocity),
            )
        })
    }

    /// Where a view that snaps stops on the way to an offset, if it goes there quickly.
    fn snap_on_the_way(&self, tag: i32, from: Vec2, to: Vec2) -> Option<Vec2> {
        self.snap(tag, to, |places, along| {
            let (from, to) = (along.position(from), along.position(to));
            if from == to {
                to
            } else {
                places.on_the_way(from, to)
            }
        })
    }

    /// Scrolls quickly, and at least to the next place if it snaps.
    pub(super) fn glide_on(&mut self, tag: i32, from: Vec2, to: Vec2, start: Instant) {
        match self.snap_on_the_way(tag, from, to) {
            // That can be further away.
            Some(place) => self.glide_to(tag, place, CALM, start),
            None => self.glide_to(tag, to, QUICK, start),
        };
    }

    /// From where the wheel scrolls a view: where that was before it was turned, and where
    /// it would be by now if it didn't snap.
    pub(super) fn turned_from(&self, tag: i32, delta: Vec2, now: Instant) -> Option<(Vec2, Vec2)> {
        let to = self.destination(tag)?;
        Some(match &self.scrolling.turn {
            Some(turn)
                if turn.tag == tag
                    && turn.to == to
                    && now.saturating_duration_since(turn.time) < PAUSE
                    && (turn.wanted - turn.from).dot(delta) > 0.0 =>
            {
                (turn.from, turn.wanted)
            }
            _ => (to, to),
        })
    }

    /// Scrolls with the wheel, from the first that [`Self::turned_from`] returned.
    pub(super) fn turn_to(&mut self, tag: i32, from: Vec2, wanted: Vec2, now: Instant) {
        let Some(to) = self.snap_on_the_way(tag, from, wanted) else {
            self.glide_to(tag, wanted, QUICK, now);
            return;
        };
        // It can be on its way there already.
        if self.destination(tag) != Some(to) {
            self.glide_to(tag, to, CALM, now);
        }
        self.scrolling.turn = Some(Turn {
            tag,
            from,
            wanted,
            to,
            time: now,
        });
    }
}

#[cfg(test)]
mod tests {
    use thinpane_runtime::{Offset, ROOT_TAG};

    use super::super::tests::{insert, view};
    use super::*;
    use kurbo::Point;

    const TAG: i32 = 2;
    const POINT: Point = Point::new(50.0, 50.0);

    fn every(interval: f32) -> Snapping {
        Snapping {
            offsets: Vec::new(),
            interval,
            shift: 0.0,
            is_free_before: false,
            is_free_after: false,
            one_at_a_time: false,
        }
    }

    fn at(offsets: &[f32]) -> Snapping {
        Snapping {
            offsets: offsets.to_vec(),
            ..every(0.0)
        }
    }

    fn places(snapping: &Snapping) -> Places<'_> {
        Places {
            snapping,
            range: 1000.0,
        }
    }

    /// A view that's 100 high and can scroll by 1000.
    fn scroll_view(snapping: Snapping) -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut data = view(0.0, 0.0, 100.0, 100.0);
        data.scrolling.range = Offset { x: 0.0, y: 1000.0 };
        data.snapping = snapping;
        insert(&mut tree, TAG, ROOT_TAG, 0, data);
        tree
    }

    fn destination(tree: &ViewTree) -> f64 {
        tree.destination(TAG).unwrap().y
    }

    #[test]
    fn finds_places() {
        let snapping = every(300.0);
        let to = |offset| {
            let places = places(&snapping);
            [
                places.next(offset, false),
                places.nearest(offset),
                places.next(offset, true),
            ]
        };
        assert_eq!(to(300.0), [300.0; 3]);
        assert_eq!(to(300.001), [300.0; 3]);
        assert_eq!(to(310.0), [300.0, 300.0, 600.0]);
        assert_eq!(to(500.0), [300.0, 600.0, 600.0]);
        // The end is one too.
        assert_eq!(to(980.0), [900.0, 1000.0, 1000.0]);

        // Items of 300 in the middle of 500 that are shown.
        let snapping = Snapping {
            shift: 100.0,
            ..every(300.0)
        };
        assert_eq!(places(&snapping).nearest(90.0), 0.0);
        assert_eq!(places(&snapping).nearest(110.0), 200.0);
        assert_eq!(places(&snapping).next(210.0, true), 500.0);

        let snapping = at(&[400.0, 200.0]);
        let to = |offset| {
            (
                places(&snapping).next(offset, false),
                places(&snapping).next(offset, true),
            )
        };
        assert_eq!(to(100.0), (0.0, 200.0));
        assert_eq!(to(200.0), (200.0, 200.0));
        assert_eq!(to(500.0), (400.0, 1000.0));
        let snapping = Snapping {
            is_free_before: true,
            is_free_after: true,
            ..at(&[400.0, 200.0])
        };
        let to = |offset| {
            (
                places(&snapping).next(offset, false),
                places(&snapping).next(offset, true),
            )
        };
        assert_eq!(to(100.0), (100.0, 100.0));
        assert_eq!(to(300.0), (200.0, 400.0));
        assert_eq!(to(500.0), (500.0, 500.0));
    }

    #[test]
    fn stops_where_a_swipe_leads() {
        let snapping = every(300.0);
        assert_eq!(places(&snapping).after_throw(20.0, 700.0, 1.0), 900.0);
        assert_eq!(places(&snapping).after_throw(720.0, 500.0, -1.0), 300.0);
        assert_eq!(places(&snapping).after_throw(720.0, 720.0, 0.0), 600.0);
        assert_eq!(places(&snapping).after_throw(720.0, 9000.0, 1.0), 1000.0);
        let snapping = Snapping {
            one_at_a_time: true,
            ..snapping
        };
        assert_eq!(places(&snapping).after_throw(20.0, 700.0, 1.0), 300.0);
        // It doesn't go through the last one at once.
        let snapping = Snapping {
            is_free_after: true,
            ..at(&[200.0, 400.0])
        };
        assert_eq!(places(&snapping).after_throw(20.0, 700.0, 1.0), 400.0);
        assert_eq!(places(&snapping).after_throw(450.0, 700.0, 1.0), 700.0);
        assert_eq!(places(&snapping).after_throw(450.0, 100.0, -1.0), 0.0);
    }

    #[test]
    fn gets_there_after_a_swipe() {
        let start = Instant::now();
        let page = Snapping {
            one_at_a_time: true,
            ..every(100.0)
        };
        let mut tree = scroll_view(page);
        tree.scroll(POINT, Vec2::new(0.0, 30.0), None);
        let thrown = tree.throw(POINT, Vec2::new(0.0, 3000.0), start);
        assert_eq!(thrown[0].target.y, 100.0);
        assert!(tree.move_glides(start + CALM / 3));
        // A click leaves it alone.
        tree.catch(POINT);
        assert!(!tree.move_glides(start + CALM * 3));
        assert_eq!(destination(&tree), 100.0);

        // Fingers that stopped first, less than halfway.
        tree.scroll(POINT, Vec2::new(0.0, 30.0), None);
        assert_eq!(tree.throw(POINT, Vec2::ZERO, start).len(), 1);
        assert!(!tree.move_glides(start + CALM * 3));
        assert_eq!(destination(&tree), 100.0);
        assert!(tree.throw(POINT, Vec2::ZERO, start).is_empty());
    }

    #[test]
    fn counts_from_the_right() {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut data = view(0.0, 0.0, 100.0, 100.0);
        data.scrolling.range = Offset { x: 1000.0, y: 0.0 };
        data.scrolling.horizontal = true;
        data.scrolling.is_mirrored = true;
        data.snapping = every(300.0);
        insert(&mut tree, TAG, ROOT_TAG, 0, data);
        let mut turn = |x, time| {
            tree.scroll(POINT, Vec2::new(x, 0.0), Some(time));
            tree.destination(TAG).unwrap().x
        };
        let start = Instant::now();
        assert_eq!(turn(-50.0, start), 700.0);
        assert_eq!(turn(-50.0, start + PAUSE * 3), 400.0);
        assert_eq!(turn(50.0, start + PAUSE * 6), 700.0);
    }

    #[test]
    fn turns_the_wheel_to_the_next_place() {
        let start = Instant::now();
        let mut tree = scroll_view(every(100.0));
        let turn = |tree: &mut ViewTree, y, time| {
            assert_eq!(tree.scroll(POINT, Vec2::new(0.0, y), Some(time)), Some(TAG));
            destination(tree)
        };
        // Those that follow quickly belong to the same page until they get further.
        assert_eq!(turn(&mut tree, 50.0, start), 100.0);
        assert_eq!(turn(&mut tree, 50.0, start + PAUSE / 2), 100.0);
        assert_eq!(turn(&mut tree, 50.0, start + PAUSE), 100.0);
        assert_eq!(turn(&mut tree, 50.0, start + PAUSE), 200.0);
        // Another one goes on, and one the other way goes back.
        let later = start + PAUSE * 3;
        assert_eq!(turn(&mut tree, 50.0, later), 300.0);
        assert_eq!(turn(&mut tree, -50.0, later), 200.0);
        // A single one can go further, though not beyond where it would.
        assert_eq!(turn(&mut tree, 250.0, later), 400.0);
    }
}
