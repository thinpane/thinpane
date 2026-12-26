//! Scrolling with the keyboard.

use std::time::Instant;

use kurbo::{Affine, Vec2};

use super::{ViewTree, linear, placement, scrolling::clamp, size};
use crate::scrollbars::PAGE_OVERLAP;

/// What a key does, in the window's directions even if a view is turned around, like
/// inverted lists are.
#[derive(Debug, Clone, Copy)]
pub enum KeyScroll {
    By(Vec2),
    /// By almost as much as is shown.
    Page {
        is_backwards: bool,
    },
    /// To the start or the end.
    All {
        is_backwards: bool,
    },
}

impl ViewTree {
    /// Scrolls what's around the focused view, or around the one that was pressed last.
    /// What a view can't scroll, the one around it does. Without any, it's the first in
    /// the window. Returns whether something moved.
    pub fn scroll_with_key(&mut self, scroll: KeyScroll, now: Instant) -> bool {
        let start = self.focus.view.or(self.focus.pressed);
        let mut next = start.filter(|tag| self.is_shown(*tag));
        let mut is_inside = false;
        while let Some(tag) = next {
            if let Some(delta) = self.key_delta(tag, scroll) {
                is_inside = true;
                if self.glide_by(tag, delta, now) {
                    self.bars.show(tag);
                    return true;
                }
            }
            next = self.views[&tag].parent;
        }
        if is_inside {
            return false;
        }
        self.first_scrolling(self.front(), scroll)
            .is_some_and(|(tag, delta)| {
                self.bars.show(tag);
                self.glide_by(tag, delta, now)
            })
    }

    /// Scrolls further than what's on its way already. Returns whether it can.
    fn glide_by(&mut self, tag: i32, delta: Vec2, start: Instant) -> bool {
        let Some((before, range)) = self.destination(tag).zip(self.scroll_range(tag)) else {
            return false;
        };
        let to = clamp(before + delta, range);
        if to != before {
            self.glide_on(tag, before, to, start);
        }
        to != before
    }

    /// How far a view should scroll in its own coordinates, or none if it doesn't in
    /// that direction.
    fn key_delta(&self, tag: i32, scroll: KeyScroll) -> Option<Vec2> {
        let data = self.views[&tag].data.as_ref()?;
        let range = self.scroll_range(tag)?;
        if !data.scrolling.enabled || range == Vec2::ZERO {
            return None;
        }
        let from_window = self.direction_from_window(tag)?;
        let axis = if range.y > 0.0 {
            Vec2::new(0.0, 1.0)
        } else {
            Vec2::new(1.0, 0.0)
        };
        let (distance, is_backwards) = match scroll {
            KeyScroll::By(delta) => {
                let delta = (from_window * delta.to_point()).to_vec2();
                let scrolls =
                    (delta.x != 0.0 && range.x > 0.0) || (delta.y != 0.0 && range.y > 0.0);
                return scrolls.then_some(delta);
            }
            KeyScroll::Page { is_backwards } => {
                let shown = size(data).to_vec2().dot(axis);
                (shown * (1.0 - PAGE_OVERLAP), is_backwards)
            }
            KeyScroll::All { is_backwards } => (range.dot(axis), is_backwards),
        };
        let is_flipped = (from_window * axis.to_point()).to_vec2().dot(axis) < 0.0;
        let is_flipped = is_flipped != (data.scrolling.is_mirrored && axis.x > 0.0);
        let sign = if is_backwards != is_flipped {
            -1.0
        } else {
            1.0
        };
        Some(axis * distance * sign)
    }

    /// From the window's directions to a view's, or none if it's scaled down to
    /// nothing.
    fn direction_from_window(&self, mut tag: i32) -> Option<Affine> {
        let mut to_window = Affine::IDENTITY;
        while let Some(parent) = self.views[&tag].parent {
            let (_, data) = self.mounted(tag);
            to_window = linear(placement(data)) * to_window;
            tag = parent;
        }
        (to_window.determinant() != 0.0).then(|| to_window.inverse())
    }

    fn first_scrolling(&self, tag: i32, scroll: KeyScroll) -> Option<(i32, Vec2)> {
        self.views[&tag].children.iter().find_map(|&child| {
            let (_, data) = self.mounted(child);
            if data.hidden {
                return None;
            }
            match self.key_delta(child, scroll) {
                Some(delta) => Some((child, delta)),
                None => self.first_scrolling(child, scroll),
            }
        })
    }
}
