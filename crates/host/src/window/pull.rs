//! Fingers on a touchpad that pull a list down to refresh it.

use kurbo::Vec2;
use winit::event::TouchPhase;

use super::OpenWindow;

/// How far they have to move first, as on a touchscreen.
const START: f64 = 10.0;

pub(super) enum Pull {
    /// They moved this far, and nothing scrolled.
    Waiting(Vec2),
    /// It's for a view until they're lifted.
    Down { tag: i32, distance: f64 },
}

impl OpenWindow {
    /// Has to be called with every movement. Returns whether that pulls something, and so
    /// doesn't scroll.
    pub(super) fn move_pull(&mut self, moved: Vec2, phase: TouchPhase) -> bool {
        if phase == TouchPhase::Started {
            self.cancel_pull();
            self.pull = Some(Pull::Waiting(Vec2::ZERO));
        }
        let Some(Pull::Down { tag, distance }) = &mut self.pull else {
            return false;
        };
        *distance += moved.y;
        let (tag, distance) = (*tag, *distance);
        match phase {
            TouchPhase::Cancelled => self.cancel_pull(),
            TouchPhase::Ended => {
                self.pull = None;
                self.runtime.pulled(tag, distance as f32, true);
            }
            TouchPhase::Started | TouchPhase::Moved => {
                self.runtime.pulled(tag, distance as f32, false);
            }
        }
        true
    }

    /// Has to be called when they moved and nothing scrolled. They only pull if that's so from
    /// the start.
    pub(super) fn start_pull(&mut self, moved: Vec2) {
        let Some(Pull::Waiting(total)) = &mut self.pull else {
            return;
        };
        *total += moved;
        let total = *total;
        if total.y < START || total.y <= total.x.abs() {
            return;
        }
        let position = self.pointer.position();
        if let Some(tag) = position.and_then(|position| self.tree.find_pullable(position)) {
            let distance = total.y - START;
            self.pull = Some(Pull::Down { tag, distance });
            self.runtime.pulled(tag, distance as f32, false);
        }
    }

    /// Lets it go back without refreshing anything.
    pub(super) fn cancel_pull(&mut self) {
        if let Some(Pull::Down { tag, .. }) = self.pull.take() {
            self.runtime.pulled(tag, 0.0, true);
        }
    }
}
