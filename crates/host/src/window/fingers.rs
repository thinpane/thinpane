//! What fingers on a touchscreen do.

use std::time::Instant;

use kurbo::{Point, Vec2};
use runtime::ScrollPhase;
use winit::{
    dpi::LogicalPosition,
    event::{Touch, TouchPhase},
};

use super::OpenWindow;
use crate::{fingers::FingerId, menu::Pressed};

impl OpenWindow {
    pub(super) fn handle_finger(&mut self, touch: &Touch) {
        let position: LogicalPosition<f64> = touch.location.to_logical(self.window.scale_factor());
        let position = Point::new(position.x, position.y);
        let id = (touch.device_id, touch.id);
        // Those that were down before it opened aren't for it.
        if self.menu.is_some() && !self.fingers.contains(id) {
            self.use_menu_with_finger(touch.phase, position);
            return;
        }
        let modifiers = self.pointer.modifiers();
        match touch.phase {
            TouchPhase::Started => {
                self.tree.catch(position);
                // JavaScript looks up where the pressed view is.
                self.report_scrolling();
                self.fingers
                    .press(id, position, modifiers, &self.tree, &self.runtime);
            }
            TouchPhase::Moved => {
                let (tree, runtime) = (&mut self.tree, &self.runtime);
                let started = self.fingers.move_to(id, position, modifiers, tree, runtime);
                if let Some(tag) = started {
                    // It may have stopped something.
                    self.report_scrolling();
                    self.report_scroll_phase(tag, ScrollPhase::DragStart);
                }
                if self.fingers.scrolls(id) {
                    self.window.request_redraw();
                }
            }
            TouchPhase::Ended => {
                self.report_scrolling();
                let (tree, runtime) = (&self.tree, &self.runtime);
                if let Some(swipe) = self.fingers.release(id, modifiers, tree, runtime) {
                    let now = Instant::now();
                    self.let_go(swipe.tag, swipe.velocity(now), now);
                }
            }
            TouchPhase::Cancelled => self.cancel_finger(id),
        }
    }

    fn let_go(&mut self, tag: i32, velocity: Vec2, now: Instant) {
        let thrown = self.tree.let_go(tag, velocity, now);
        self.report_swipe_end(tag, thrown.as_slice());
    }

    fn cancel_finger(&mut self, id: FingerId) {
        let (tree, runtime) = (&self.tree, &self.runtime);
        let modifiers = self.pointer.modifiers();
        if let Some(tag) = self.fingers.cancel(id, modifiers, tree, runtime) {
            self.let_go(tag, Vec2::ZERO, Instant::now());
        }
    }

    /// Lets go of everything, because their ends may never come.
    pub(super) fn cancel_fingers(&mut self) {
        for id in self.fingers.ids() {
            self.cancel_finger(id);
        }
    }

    fn use_menu_with_finger(&mut self, phase: TouchPhase, position: Point) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        if phase == TouchPhase::Started && !menu.contains(position) {
            self.close_menu();
            return;
        }
        let is_down = matches!(phase, TouchPhase::Started | TouchPhase::Moved);
        if menu.move_mouse(is_down.then_some(position)) {
            self.window.request_redraw();
        }
        if phase == TouchPhase::Ended
            && let Some(edit) = menu.pick_at(position)
        {
            self.use_menu(Pressed::Pick(edit));
        }
    }
}
