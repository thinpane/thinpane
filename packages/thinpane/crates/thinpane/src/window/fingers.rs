//! What fingers on a touchscreen do.

use std::time::Instant;

use kurbo::{Point, Vec2};
use thinpane_runtime::ScrollPhase;
use thinpane_text::Unit;
use winit::event::{FingerId, TouchPhase};

use super::{OpenWindow, title_bar::TitleBarPress};
use crate::{fingers::Lifted, menu::Pressed};

/// Where the menu opens, for the finger not to hide it.
const BELOW_FINGER: Vec2 = Vec2::new(0.0, 16.0);

impl OpenWindow {
    pub(super) fn handle_finger(&mut self, id: FingerId, phase: TouchPhase, position: Point) {
        // Those that were down before it opened aren't for it.
        if self.menu.is_some() && !self.fingers.contains(id) {
            self.use_menu_with_finger(phase, position);
            return;
        }
        if self.touch_default_title_bar(id, phase, position) {
            return;
        }
        let modifiers = self.pointer.modifiers();
        match phase {
            TouchPhase::Started => {
                // Systems only let the mouse move windows.
                self.title_bar_press = TitleBarPress::None;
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
                match self.fingers.release(id, modifiers, tree, runtime) {
                    Some(Lifted::Swipe(swipe)) => {
                        let now = Instant::now();
                        self.let_go(swipe.tag, swipe.velocity(now), now);
                    }
                    Some(Lifted::Tap {
                        target,
                        position,
                        count,
                    }) => {
                        if self.tap_input(position, count) {
                            return;
                        }
                        self.press_text_at(target, position, count);
                        self.share_selection();
                    }
                    None => {}
                }
            }
            TouchPhase::Cancelled => self.cancel_finger(id),
        }
    }

    /// Has to be called when [`Fingers::next_hold`] is. Selects a word, and opens the menu
    /// for it.
    ///
    /// [`Fingers::next_hold`]: crate::fingers::Fingers::next_hold
    pub(super) fn check_held_finger(&mut self, now: Instant) {
        let Some((id, position)) = self.fingers.take_held(now) else {
            return;
        };
        if self.menu.is_none() && self.tree.press_for_menu(position, Unit::Word) {
            let modifiers = self.pointer.modifiers();
            // Lifting it is neither a press nor for the menu.
            self.fingers
                .finish(id, modifiers, &self.tree, &self.runtime);
            self.share_selection();
            self.open_menu(position + BELOW_FINGER);
        }
    }

    fn let_go(&mut self, tag: i32, velocity: Vec2, now: Instant) {
        let thrown = self.tree.let_go(tag, velocity, now);
        self.report_swipe_end(tag, thrown.as_slice());
    }

    pub(super) fn cancel_finger(&mut self, id: FingerId) {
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
