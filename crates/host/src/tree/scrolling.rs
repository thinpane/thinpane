//! Scrolling, at once or over a few frames.

use std::{
    mem,
    time::{Duration, Instant},
};

use kurbo::{Affine, Point, Vec2};

use runtime::{Scrolling, ViewData};

use super::{View, ViewTree, linear, placement};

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
    pace: Pace,
    /// Where it was put last.
    at: Vec2,
}

#[derive(Clone, Copy)]
enum Pace {
    /// It gets there in this time.
    Within(Duration),
    /// It was thrown, and loses its speed by this much of it a second.
    Slowing(f64),
    /// The same, but it only stops at its end.
    Snapping(f64),
}

/// A view that was thrown.
pub struct Throw {
    pub tag: i32,
    /// The one of the swipe, in logical pixels a second.
    pub velocity: Vec2,
    /// Where it will stop.
    pub target: Vec2,
}

/// It has arrived when it's closer than this, in logical pixels.
pub(super) const CLOSE: f64 = 0.5;

/// How fast something thrown gets to where it snaps, at least, if that isn't about as far
/// as it would go by itself. It's what `decelerationRate="fast"` means.
const SNAP_FRICTION: f64 = 10.0;

/// How fast a view can go when swipes add up, in logical pixels a second. Nothing can be made
/// out at that speed.
const MAX_SPEED: f64 = 24000.0;

/// Swipes that follow each other add up, so that far away places are a few of them away.
pub(super) struct LastSwipe {
    start: Instant,
    /// How fast the fingers were.
    speed: f64,
    /// How fast the view was at the start, with what was added.
    velocity: Vec2,
    friction: f64,
    /// When the view still went on.
    seen: Instant,
}

impl LastSwipe {
    /// The velocity of one that follows it. That gets all of this one's if it's as fast and
    /// comes soon. It fades from there, as people notice when it's all or nothing.
    fn add_to(&self, velocity: Vec2, now: Instant) -> Vec2 {
        if self.velocity.dot(velocity) <= 0.0 {
            return velocity;
        }
        let passed = self.seen.saturating_duration_since(self.start);
        let speed_left = (-self.friction * passed.as_secs_f64()).exp();
        let waited = now.saturating_duration_since(self.seen).as_secs_f64();
        let part = (speed_left / 0.5).min(1.0)
            * ((0.5 - waited) / 0.25).clamp(0.0, 1.0)
            * (velocity.hypot() / self.speed).min(1.0);
        let sum = self.velocity * part + velocity;
        sum * (MAX_SPEED / sum.hypot()).min(1.0)
    }
}

impl Glide {
    /// Where it is at a time, and whether that's the end.
    fn step(&self, now: Instant, range: Vec2) -> (Vec2, bool) {
        let end = clamp(self.to, range);
        let passed = now.saturating_duration_since(self.start);
        let at = match self.pace {
            Pace::Within(duration) => {
                let progress = passed.div_duration_f64(duration).min(1.0);
                // It starts at once and slows down.
                end + (self.from - end) * (1.0 - progress).powi(3)
            }
            Pace::Slowing(friction) | Pace::Snapping(friction) => {
                let left = (self.from - self.to) * (-friction * passed.as_secs_f64()).exp();
                if left.hypot() < CLOSE {
                    end
                } else {
                    // It hits the end of the content at full speed.
                    clamp(self.to + left, range)
                }
            }
        };
        (at, at == end)
    }

    fn is_thrown(&self) -> bool {
        !matches!(self.pace, Pace::Within(_))
    }
}

fn delta_in(from_window: Affine, delta: Vec2) -> Vec2 {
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

    /// The first item that's at least partly visible in a view that should keep
    /// it in place, and where that is.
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

    /// Where it's on its way to, or else where it is. What was thrown counts as being
    /// where it is, since whatever scrolls it next stops it.
    pub(super) fn destination(&self, tag: i32) -> Option<Vec2> {
        match self.glides.get(&tag) {
            Some(glide) if !glide.is_thrown() => Some(clamp(glide.to, self.scroll_range(tag)?)),
            _ => self.position(tag),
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
        self.last_swipes.remove(&tag);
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
            pace: Pace::Within(duration),
            at: from,
        };
        self.glides.insert(tag, glide);
        true
    }

    /// Goes on by itself after a swipe.
    fn throw_to(&mut self, tag: i32, to: Vec2, pace: Pace, start: Instant) {
        self.stop_glide(tag);
        let from = self.position(tag).unwrap_or(to);
        let glide = Glide {
            from,
            to,
            start,
            pace,
            at: from,
        };
        self.glides.insert(tag, glide);
    }

    /// After the user scrolled a view that snaps in a way that doesn't.
    pub(super) fn settle(&mut self, tag: i32, start: Instant) {
        if !self.glides.contains_key(&tag)
            && let Some((from, to)) = self.position(tag).zip(self.nearest_snap(tag))
            && from != to
        {
            self.throw_to(tag, to, Pace::Snapping(SNAP_FRICTION), start);
        }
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
                if self.place(tag, to) && glide.is_thrown() {
                    self.bars.show(tag);
                }
                glide.at = self.position(tag).unwrap_or(to);
            }
            if is_done {
                self.arrived.push(tag);
            } else {
                self.glides.insert(tag, glide);
                if let Some(swipe) = self.last_swipes.get_mut(&tag) {
                    swipe.seen = now;
                }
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
            let position = match start {
                Some(start) => self.turned_from(tag, delta_in(from_window, delta), start),
                None => self.position(tag).map(|from| (from, from)),
            };
            if view.input.is_some() || data.scrolling.enabled {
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

    /// Lets what's at a point in the window go on by itself after a swipe, at a velocity in
    /// logical pixels a second, which can be zero. Those that snap do that in any case. In a
    /// direction that a view can't scroll any further, it's for the one around it. Returns
    /// those that move.
    pub fn throw(&mut self, point: Point, mut velocity: Vec2, start: Instant) -> Vec<Throw> {
        let mut thrown = Vec::new();
        let Some(target) = self.hit_test(point) else {
            return thrown;
        };
        let mut from_window = linear(target.from_window);
        let mut next = Some(target.tag);
        while let Some(tag) = next {
            let view = &self.views[&tag];
            let Some(data) = &view.data else {
                break;
            };
            let to_parent = linear(placement(data));
            next = view.parent;
            let wanted = delta_in(from_window, velocity);
            let (taken, throw) = self.throw_view(tag, wanted, start);
            velocity = (from_window.inverse() * (wanted - taken).to_point()).to_vec2();
            thrown.extend(throw);
            from_window = to_parent * from_window;
        }
        thrown
    }

    /// Does it for one view, with a velocity in its own coordinates. Returns how much of that
    /// is in directions it can scroll.
    fn throw_view(&mut self, tag: i32, wanted: Vec2, start: Instant) -> (Vec2, Option<Throw>) {
        let mut taken = Vec2::ZERO;
        let (view, data) = self.mounted(tag);
        let Some((from, range)) = self
            .position(tag)
            .zip(self.scroll_range(tag))
            .filter(|_| Self::is_usable(view, data))
        else {
            return (taken, None);
        };
        // At 1 it would never stop.
        let rate = f64::from(data.scrolling.deceleration_rate).clamp(0.0, 0.9999);
        let friction = -rate.ln() * 1000.0;
        let can_move = |wanted: f64, from: f64, range: f64| {
            (wanted > 0.0 && from < range) || (wanted < 0.0 && from > 0.0)
        };
        if can_move(wanted.x, from.x, range.x) {
            taken.x = wanted.x;
        }
        if can_move(wanted.y, from.y, range.y) {
            taken.y = wanted.y;
        }
        let one_at_a_time = data.snapping.one_at_a_time;
        let last = self.last_swipes.get(&tag);
        let velocity = last.map_or(taken, |last| last.add_to(taken, start));
        let free = from + velocity / friction;
        let (to, pace) = match self.snap_after_throw(tag, from, free, taken) {
            Some(to) => {
                let needed = taken.hypot() / (to - from).hypot();
                let is_natural = !one_at_a_time && needed >= friction / 2.0;
                let friction = if is_natural {
                    needed
                } else {
                    needed.max(SNAP_FRICTION)
                };
                (to, Pace::Snapping(friction))
            }
            None => (free, Pace::Slowing(friction)),
        };
        let is_far = match pace {
            Pace::Snapping(_) => to != from,
            _ => (to - from).hypot() >= CLOSE,
        };
        // Then something else moves it.
        let is_busy = taken == Vec2::ZERO && self.glides.contains_key(&tag);
        if !is_far || is_busy {
            return (taken, None);
        }
        self.throw_to(tag, to, pace, start);
        // What snaps goes to the next place each time.
        if let Pace::Slowing(friction) = pace {
            let swipe = LastSwipe {
                start,
                speed: taken.hypot(),
                velocity,
                friction,
                seen: start,
            };
            self.last_swipes.insert(tag, swipe);
        }
        let throw = Throw {
            tag,
            velocity: taken,
            target: clamp(to, range),
        };
        (taken, Some(throw))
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

    /// Lets a view go on by itself after a finger scrolled it, like [`ViewTree::throw`].
    pub fn let_go(&mut self, tag: i32, velocity: Vec2, start: Instant) -> Option<Throw> {
        let velocity = self.delta_inside(tag, velocity)?;
        self.throw_view(tag, velocity, start).1
    }

    /// The same distance in a view's own coordinates, if it's still there.
    fn delta_inside(&self, tag: i32, delta: Vec2) -> Option<Vec2> {
        self.views.get(&tag)?.data.as_ref()?;
        let to_window = linear(self.to_window(tag));
        // A view scaled down to nothing has none.
        (to_window.determinant() != 0.0).then(|| delta_in(to_window.inverse(), delta))
    }

    /// Stops what was thrown and is at a point in the window, unless it's about to snap.
    pub fn catch(&mut self, point: Point) {
        let mut next = self.hit_test(point).map(|target| target.tag);
        while let Some(tag) = next {
            let glide = self.glides.get(&tag);
            if glide.is_some_and(|glide| matches!(glide.pace, Pace::Slowing(_))) {
                self.stop_glide(tag);
            }
            next = self.views[&tag].parent;
        }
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
        let mut tree = ViewTree::new(ROOT_TAG);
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
    fn goes_on_after_a_swipe() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut tree = scroll_view();
        let throw = |tree: &mut ViewTree, y| {
            let thrown = tree.throw(POINT, Vec2::new(0.0, y), start);
            thrown.first().map(|throw| throw.target.y.round())
        };
        // Each millisecond takes 0.2% of the speed.
        assert_eq!(throw(&mut tree, 200.0), Some(100.0));
        assert!(tree.move_glides(after(100)));
        assert!((18.0..19.0).contains(&scroll(&tree)));
        assert!(tree.move_glides(after(1000)));
        assert!((86.0..87.0).contains(&scroll(&tree)));
        assert!(!tree.move_glides(after(3000)));
        assert_eq!(scroll(&tree).round(), 100.0);
        assert_eq!(tree.take_arrived(), [TAG]);

        // The end doesn't slow it down before it's there, and nothing goes further.
        assert_eq!(throw(&mut tree, 2000.0), Some(200.0));
        assert!(tree.move_glides(after(50)));
        assert!(scroll(&tree) > 190.0);
        assert!(!tree.move_glides(after(100)));
        assert_eq!(throw(&mut tree, 2000.0), None);

        // A click stops it, and so does the wheel, which goes on from there.
        throw(&mut tree, -200.0);
        tree.move_glides(after(100));
        let before = scroll(&tree);
        tree.catch(POINT);
        assert!(!tree.move_glides(after(200)));
        assert_eq!(scroll(&tree), before);
        throw(&mut tree, -200.0);
        tree.scroll(POINT, Vec2::new(0.0, 10.0), Some(start));
        assert!(!tree.move_glides(start + QUICK));
        assert_eq!(scroll(&tree), before + 10.0);

        // The app can say that it stops at once.
        let mut data = tree.views[&TAG].data.clone().unwrap();
        data.scrolling.deceleration_rate = 0.0;
        tree.apply(vec![MountOperation::Update {
            tag: TAG,
            view: data,
        }]);
        assert_eq!(throw(&mut tree, -200.0), None);
    }

    #[test]
    fn adds_up_swipes() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        // The first is stopped after a time, and the second ends after another.
        let velocity_of_second = |first: f64, second: f64, stop, end| {
            let mut tree = scroll_view();
            let mut data = tree.views[&TAG].data.clone().unwrap();
            data.scrolling.range.y = 1e6;
            tree.apply(vec![MountOperation::Update {
                tag: TAG,
                view: data,
            }]);
            tree.scroll(POINT, Vec2::new(0.0, 5e5), None);
            tree.throw(POINT, Vec2::new(0.0, first), start);
            tree.move_glides(after(stop));
            // The fingers stop it when they're back.
            tree.scroll(POINT, Vec2::new(0.0, second / 100.0), None);
            let from = scroll(&tree);
            let thrown = tree.throw(POINT, Vec2::new(0.0, second), after(end));
            assert_eq!(thrown[0].velocity.y, second);
            // Each millisecond takes 0.2% of the speed.
            ((thrown[0].target.y - from) * -0.998_f64.ln() * 1000.0).round()
        };
        assert_eq!(velocity_of_second(2000.0, 2000.0, 200, 400), 4000.0);
        assert_eq!(velocity_of_second(-2000.0, -3000.0, 200, 400), -5000.0);
        assert_eq!(velocity_of_second(20000.0, 20000.0, 200, 400), MAX_SPEED);
        assert_eq!(velocity_of_second(2000.0, -2000.0, 200, 400), -2000.0);
        // A gentle one, one after the view slowed down, and one that takes long.
        assert_eq!(velocity_of_second(2000.0, 500.0, 200, 400), 1000.0);
        assert_eq!(velocity_of_second(2000.0, 2000.0, 1000, 1200), 2540.0);
        assert_eq!(velocity_of_second(2000.0, 2000.0, 200, 575), 3000.0);
        // After a pause, however fast it was.
        assert_eq!(velocity_of_second(20000.0, 1500.0, 200, 800), 1500.0);
    }

    #[test]
    fn throws_each_direction_where_it_can_go() {
        let mut tree = scroll_view();
        let mut data = view(0.0, 0.0, 100.0, 100.0);
        data.scrolling.range = Offset { x: 200.0, y: 0.0 };
        insert(&mut tree, 3, TAG, 0, data);
        let thrown = tree.throw(POINT, Vec2::new(100.0, 200.0), Instant::now());
        let velocities: Vec<_> = thrown
            .iter()
            .map(|throw| (throw.tag, throw.velocity))
            .collect();
        assert_eq!(
            velocities,
            [(3, Vec2::new(100.0, 0.0)), (TAG, Vec2::new(0.0, 200.0))]
        );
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
