//! Scrollbars, which are in front of what they scroll and hide while nobody uses them.

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    time::{Duration, Instant},
};

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, Point, Rect, RoundedRect, Stroke, Vec2};
use peniko::{Color, Fill};

/// How long they stay after they were used, and then take to fade out.
const STAY: Duration = Duration::from_millis(1000);
const FADE: Duration = Duration::from_millis(250);

/// How wide a bar is, and that together with the space around it, which can be pressed too.
const WIDTH: f64 = 4.0;
const SPACE: f64 = 9.0;
/// The same while the mouse is on it.
const WIDE_WIDTH: f64 = 7.0;
const WIDE_SPACE: f64 = 12.0;

/// How short the part that moves can get, unless there's no room for it.
const MIN_LENGTH: f64 = 24.0;

/// How much of what was shown still is after scrolling by a page.
pub const PAGE_OVERLAP: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn of(self, vector: Vec2) -> f64 {
        match self {
            Self::Horizontal => vector.x,
            Self::Vertical => vector.y,
        }
    }

    fn vector(self, length: f64) -> Vec2 {
        match self {
            Self::Horizontal => Vec2::new(length, 0.0),
            Self::Vertical => Vec2::new(0.0, length),
        }
    }
}

/// What the bars of a view depend on.
#[derive(Debug, Clone, Copy)]
pub struct Content {
    /// Where it's shown in the view.
    pub area: Rect,
    pub scroll: Vec2,
    /// How far it can scroll. Zero where the view has no bar.
    pub range: Vec2,
    /// How round its corners are, which bars stay out of.
    pub radius: f64,
    pub is_white: bool,
    /// Whether the vertical one is on the left.
    pub is_mirrored: bool,
}

impl Content {
    /// Less than a pixel comes from rounding.
    pub fn has_bar(&self, axis: Axis) -> bool {
        axis.of(self.range) >= 1.0
    }

    /// Where a bar can move, over its whole width.
    fn track(&self, axis: Axis, space: f64) -> Rect {
        let Rect { x0, y0, x1, y1 } = self.area;
        // They don't meet in the corner.
        let corner = if self.has_bar(Axis::Horizontal) && self.has_bar(Axis::Vertical) {
            WIDE_SPACE
        } else {
            0.0
        };
        // How far the edge curves in where the bar is.
        let margin = (SPACE - WIDTH) / 2.0;
        let straight = (self.radius - margin).max(0.0);
        let curve = self.radius - (self.radius.powi(2) - straight.powi(2)).sqrt();
        let end = (curve - margin).max(0.0);
        let along = |start: f64, stop: f64| {
            let middle = (start + stop) / 2.0;
            let start = (start + end).min(middle);
            (start, (stop - end.max(corner)).max(start))
        };
        match axis {
            Axis::Horizontal if self.is_mirrored => {
                let (x1, x0) = along(-x1, -x0);
                Rect::new(-x0, (y1 - space).max(y0), -x1, y1)
            }
            Axis::Horizontal => {
                let (x0, x1) = along(x0, x1);
                Rect::new(x0, (y1 - space).max(y0), x1, y1)
            }
            Axis::Vertical => {
                let (y0, y1) = along(y0, y1);
                if self.is_mirrored {
                    Rect::new(x0, y0, (x0 + space).min(x1), y1)
                } else {
                    Rect::new((x1 - space).max(x0), y0, x1, y1)
                }
            }
        }
    }

    /// How long the track is, how long the part that moves is, and where that starts.
    fn lengths(&self, axis: Axis) -> (f64, f64, f64) {
        let track = axis.of(self.track(axis, 0.0).size().to_vec2());
        let shown = axis.of(self.area.size().to_vec2());
        let range = axis.of(self.range);
        let length = (track * shown / (shown + range)).max(MIN_LENGTH.min(track / 2.0));
        let start = (track - length) * axis.of(self.scroll) / range;
        (track, length, start)
    }

    /// How far a point in the view is from the start of the track.
    fn along_track(&self, axis: Axis, point: Point) -> f64 {
        axis.of(point - self.track(axis, 0.0).origin())
    }

    /// The bar at a point in the view.
    fn bar_at(&self, point: Point, wide: Option<Axis>) -> Option<Axis> {
        [Axis::Vertical, Axis::Horizontal].into_iter().find(|axis| {
            let space = if wide == Some(*axis) {
                WIDE_SPACE
            } else {
                SPACE
            };
            self.has_bar(*axis) && self.track(*axis, space).contains(point)
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    bar: (i32, Axis),
    /// From the start of the part that moves to the mouse, if that was pressed.
    grip: Option<f64>,
    /// Where the mouse is in the window.
    mouse: Point,
}

pub struct Scrollbars {
    /// The views whose bars show, and when they were used last.
    used: BTreeMap<i32, Instant>,
    /// Those that were used since the last frame.
    new: BTreeSet<i32>,
    /// The bar that the mouse is on.
    hovered: Option<(i32, Axis)>,
    drag: Option<Drag>,
    /// When the last frame was.
    now: Instant,
    /// Whether they fade out, instead of just going.
    fades: bool,
    /// When some start to fade.
    next: Option<Instant>,
}

impl Scrollbars {
    pub fn new() -> Self {
        Self {
            used: BTreeMap::new(),
            new: BTreeSet::new(),
            hovered: None,
            drag: None,
            now: Instant::now(),
            fades: true,
            next: None,
        }
    }

    /// Shows a view's from the next frame on.
    pub fn show(&mut self, tag: i32) {
        self.new.insert(tag);
    }

    pub fn remove(&mut self, tag: i32) {
        self.used.remove(&tag);
        self.new.remove(&tag);
        self.hovered = self.hovered.filter(|bar| bar.0 != tag);
        self.drag = self.drag.filter(|drag| drag.bar.0 != tag);
    }

    /// Has to be called before each frame. Returns whether another one is needed.
    pub fn update(&mut self, now: Instant, fades: bool) -> bool {
        self.now = now;
        self.fades = fades;
        let held = self.held();
        for tag in mem::take(&mut self.new).into_iter().chain(held) {
            self.used.insert(tag, now);
        }
        let end = if fades { STAY + FADE } else { STAY };
        self.used
            .retain(|_, used| now.saturating_duration_since(*used) < end);
        // The mouse keeps that one.
        let others = self.used.iter().filter(|(tag, _)| Some(**tag) != held);
        let starts = others.map(|(_, used)| *used + STAY);
        self.next = starts.clone().filter(|start| *start > now).min();
        starts.clone().any(|start| start <= now)
    }

    /// When a frame is needed because some start to fade.
    pub fn next(&self) -> Option<Instant> {
        self.next
    }

    /// Whether that's now. It's only so once.
    pub fn take_due(&mut self, now: Instant) -> bool {
        self.next.take_if(|next| *next <= now).is_some()
    }

    /// The view whose bar the mouse is on, or drags.
    fn held(&self) -> Option<i32> {
        self.drag
            .map(|drag| drag.bar)
            .or(self.hovered)
            .map(|(tag, _)| tag)
    }

    /// How opaque a view's are, from 0 to 1.
    fn opacity(&self, tag: i32) -> f32 {
        let Some(used) = self.used.get(&tag) else {
            return 0.0;
        };
        let faded = self.now.saturating_duration_since(*used + STAY);
        (1.0 - faded.as_secs_f32() / FADE.as_secs_f32()).max(0.0)
    }

    /// The mouse moved in these views. Returns whether that needs a frame.
    pub fn touch(&mut self, tags: impl Iterator<Item = i32>, now: Instant) -> bool {
        let mut is_new = false;
        for tag in tags {
            match self.used.get_mut(&tag) {
                // They only have to stay for longer.
                Some(used) if now.saturating_duration_since(*used) < STAY => *used = now,
                _ => {
                    self.new.insert(tag);
                    is_new = true;
                }
            }
        }
        is_new
    }

    /// The mouse is on this bar now, or on none. Returns whether that needs a frame.
    pub fn hover(&mut self, bar: Option<(i32, Axis)>) -> bool {
        let old = mem::replace(&mut self.hovered, bar);
        if let Some((tag, _)) = old.filter(|_| old != bar) {
            // They stay for a while.
            self.new.insert(tag);
        }
        old != bar
    }

    /// The one that looks wide.
    fn wide(&self) -> Option<(i32, Axis)> {
        self.drag.map(|drag| drag.bar).or(self.hovered)
    }

    /// The bar at a point in a view, if it shows.
    pub fn at(&self, tag: i32, content: &Content, is_kept: bool, point: Point) -> Option<Axis> {
        let wide = self.wide().filter(|bar| bar.0 == tag).map(|bar| bar.1);
        (is_kept || self.used.contains_key(&tag))
            .then(|| content.bar_at(point, wide))
            .flatten()
    }

    /// The mouse was pressed at a point on a bar. Returns how far to scroll for that.
    pub fn press(
        &mut self,
        bar: (i32, Axis),
        content: &Content,
        point: Point,
        mouse: Point,
    ) -> Vec2 {
        let (_, axis) = bar;
        let (_, length, start) = content.lengths(axis);
        let grip = content.along_track(axis, point) - start;
        let is_on_it = (0.0..length).contains(&grip);
        self.drag = Some(Drag {
            bar,
            grip: is_on_it.then_some(grip),
            mouse,
        });
        if is_on_it {
            return Vec2::ZERO;
        }
        let page = axis.of(content.area.size().to_vec2()) * (1.0 - PAGE_OVERLAP);
        axis.vector(page.copysign(grip))
    }

    /// The view whose bar the mouse holds.
    pub fn dragged(&self) -> Option<i32> {
        self.drag.map(|drag| drag.bar.0)
    }

    /// The mouse moved to a point in that view. Returns where to scroll to.
    pub fn drag(&mut self, content: &Content, point: Point, mouse: Point) -> Option<Vec2> {
        let drag = self.drag.as_mut()?;
        drag.mouse = mouse;
        let (_, axis) = drag.bar;
        let (track, length, _) = content.lengths(axis);
        let start = content.along_track(axis, point) - drag.grip?;
        let range = axis.of(content.range);
        let to = (start / (track - length) * range).clamp(0.0, range);
        let across = content.scroll - axis.vector(axis.of(content.scroll));
        Some(across + axis.vector(to))
    }

    /// The mouse lets go. Returns where in the window it is, if it held one.
    pub fn release(&mut self) -> Option<Point> {
        let drag = self.drag.take()?;
        self.new.insert(drag.bar.0);
        Some(drag.mouse)
    }

    /// Draws a view's, with its coordinates.
    pub fn draw(
        &self,
        tag: i32,
        content: &Content,
        is_kept: bool,
        scene: &mut impl PaintScene,
        transform: Affine,
    ) {
        let opacity = if is_kept { 1.0 } else { self.opacity(tag) };
        if opacity <= 0.0 {
            return;
        }
        let (fill, edge) = if content.is_white {
            (Color::WHITE, Color::BLACK)
        } else {
            (Color::BLACK, Color::WHITE)
        };
        for axis in [Axis::Horizontal, Axis::Vertical] {
            if !content.has_bar(axis) {
                continue;
            }
            let is_wide = self.wide() == Some((tag, axis));
            let (width, space) = if is_wide {
                (WIDE_WIDTH, WIDE_SPACE)
            } else {
                (WIDTH, SPACE)
            };
            let smooth = AntiAliasing::Enabled;
            let track = content.track(axis, space);
            if is_wide {
                let color = fill.multiply_alpha(0.1 * opacity);
                scene.fill(Fill::NonZero, transform, color, None, &track, smooth);
            }
            let margin = (space - width) / 2.0;
            let (_, length, start) = content.lengths(axis);
            let bar = match axis {
                Axis::Horizontal => Rect::new(
                    track.x0 + start,
                    track.y0,
                    track.x0 + start + length,
                    track.y1,
                ),
                Axis::Vertical => Rect::new(
                    track.x0,
                    track.y0 + start,
                    track.x1,
                    track.y0 + start + length,
                ),
            };
            let bar = RoundedRect::from_rect(bar.inset(-margin), width / 2.0);
            // The edge shows it on any background.
            let line = Stroke::new(1.0);
            let around = RoundedRect::from_rect(bar.rect().inset(0.5), width / 2.0 + 0.5);
            let edge = edge.multiply_alpha(0.35 * opacity);
            scene.stroke(&line, transform, edge, None, &around, smooth);
            let fill = fill.multiply_alpha(if is_wide { 0.65 } else { 0.5 } * opacity);
            scene.fill(Fill::NonZero, transform, fill, None, &bar, smooth);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAG: i32 = 2;

    fn content(scroll: f64) -> Content {
        Content {
            area: Rect::new(10.0, 10.0, 110.0, 210.0),
            scroll: Vec2::new(0.0, scroll),
            range: Vec2::new(0.0, 200.0),
            radius: 0.0,
            is_white: false,
            is_mirrored: false,
        }
    }

    #[test]
    fn hides_after_a_while() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut bars = Scrollbars::new();
        assert!(!bars.update(start, true));
        assert_eq!((bars.opacity(TAG), bars.next()), (0.0, None));

        bars.show(TAG);
        assert!(!bars.update(start, true));
        assert_eq!((bars.opacity(TAG), bars.next()), (1.0, Some(after(1000))));
        // It stays longer without another frame.
        assert!(!bars.touch([TAG].into_iter(), after(500)));
        assert!(bars.take_due(after(1000)));
        assert!(!bars.take_due(after(1000)));
        assert!(!bars.update(after(1000), true));
        assert_eq!((bars.opacity(TAG), bars.next()), (1.0, Some(after(1500))));

        assert!(bars.update(after(1625), true));
        assert_eq!((bars.opacity(TAG), bars.next()), (0.5, None));
        assert!(bars.touch([TAG].into_iter(), after(1625)));
        assert!(!bars.update(after(1700), true));
        assert_eq!(bars.opacity(TAG), 1.0);

        // Without fading it's gone at once.
        assert!(!bars.update(after(2700), false));
        assert_eq!((bars.opacity(TAG), bars.next()), (0.0, None));
    }

    #[test]
    fn stays_under_the_mouse() {
        let start = Instant::now();
        let mut bars = Scrollbars::new();
        let on_it = Point::new(105.0, 50.0);
        assert_eq!(bars.at(TAG, &content(0.0), false, on_it), None);
        bars.show(TAG);
        bars.update(start, true);
        let bar = bars.at(TAG, &content(0.0), false, on_it);
        assert_eq!(bar, Some(Axis::Vertical));
        let bar = bar.map(|axis| (TAG, axis));
        assert!(bars.hover(bar));
        assert!(!bars.hover(bar));
        assert!(!bars.update(start + STAY * 5, true));
        assert_eq!((bars.opacity(TAG), bars.next()), (1.0, None));
        assert!(bars.hover(None));
        assert!(!bars.update(start + STAY * 6, true));
        assert_eq!(bars.next(), Some(start + STAY * 7));
        assert!(!bars.update(start + STAY * 8, true));
        assert_eq!(bars.opacity(TAG), 0.0);
    }

    #[test]
    fn follows_the_mouse() {
        let mut bars = Scrollbars::new();
        let bar = (TAG, Axis::Vertical);
        // It's 100 long, and starts at 50 of 200 in the view.
        let halfway = content(100.0);
        let at = |y| Point::new(105.0, y);
        assert_eq!(halfway.lengths(Axis::Vertical), (200.0, 100.0, 50.0));
        assert_eq!(bars.press(bar, &halfway, at(80.0), at(80.0)), Vec2::ZERO);
        let mut drag = |y| bars.drag(&halfway, at(y), at(y)).unwrap().y;
        assert_eq!(drag(80.0), 100.0);
        assert_eq!(drag(105.0), 150.0);
        assert_eq!(drag(500.0), 200.0);
        assert_eq!(drag(-500.0), 0.0);
        assert_eq!(bars.release(), Some(at(-500.0)));
        assert_eq!(bars.release(), None);

        // Next to it, a press scrolls by almost a page.
        let press = bars.press(bar, &halfway, at(20.0), at(20.0));
        assert_eq!(press, Vec2::new(0.0, -180.0));
        assert_eq!(bars.drag(&halfway, at(30.0), at(30.0)), None);
        let press = bars.press(bar, &halfway, at(200.0), at(200.0));
        assert_eq!(press, Vec2::new(0.0, 180.0));
    }

    #[test]
    fn has_room_for_both() {
        let both = Content {
            range: Vec2::new(10_000.0, 0.5),
            ..content(0.0)
        };
        assert!(!both.has_bar(Axis::Vertical));
        assert_eq!(both.lengths(Axis::Horizontal), (100.0, MIN_LENGTH, 0.0));
        let both = Content {
            range: Vec2::new(100.0, 100.0),
            ..both
        };
        assert_eq!(both.lengths(Axis::Horizontal).0, 100.0 - WIDE_SPACE);
        let corner = Point::new(109.0, 209.0);
        assert_eq!(both.bar_at(corner, None), None);

        let round = Content {
            radius: 30.0,
            ..content(0.0)
        };
        let track = round.track(Axis::Vertical, SPACE);
        assert!(track.y0 > 20.0 && track.y1 < 200.0);
        assert_eq!(round.along_track(Axis::Vertical, track.origin()), 0.0);
    }
}
