//! Scrolling with a wheel or a touchpad, and what the app is told about it.

use std::time::Instant;

use kurbo::Vec2;
use thinpane_runtime::{Offset, ScrollPhase};
use winit::event::{MouseScrollDelta, TouchPhase};

use super::OpenWindow;
use crate::{swipe::Swipe, tree::Throw};

/// How far an arrow key scrolls, in logical pixels.
pub(super) const SCROLL_STEP: f64 = 50.0;

/// How far one click of a mouse wheel does. Windows counts lines instead, usually three for each,
/// and they're as high as in Chromium.
const WHEEL_STEP: f64 = if cfg!(windows) { 100.0 / 3.0 } else { 50.0 };

impl OpenWindow {
    pub(super) fn scroll(&mut self, delta: MouseScrollDelta, phase: TouchPhase) {
        let (delta, is_drag) = match delta {
            MouseScrollDelta::LineDelta(x, y) => {
                (Vec2::new(x.into(), y.into()) * WHEEL_STEP, false)
            }
            MouseScrollDelta::PixelDelta(delta) => {
                let delta = delta.to_logical::<f64>(self.window.scale_factor());
                (Vec2::new(delta.x, delta.y), true)
            }
            _ => return,
        };
        let is_pull = is_drag && self.move_pull(delta, phase);
        if is_pull || self.menu.is_some() {
            return;
        }
        if let Some(position) = self.pointer.position()
            && self
                .tree
                .turn_input_wheel(position, -delta, self.input_modifiers())
        {
            return;
        }
        let now = Instant::now();
        if phase == TouchPhase::Started {
            self.swipe_start = (delta == Vec2::ZERO).then_some(now);
        }
        // A finger moves it directly, but a wheel jumps.
        let start = (!is_drag).then_some(now);
        // It says how the content moves, which is the other way.
        if let Some(tag) = self
            .pointer
            .position()
            .and_then(|position| self.tree.scroll(position, -delta, start))
        {
            if is_drag && self.swipe.is_none() {
                let mut swipe = Swipe::new(tag);
                if let Some(start) = self.swipe_start.take() {
                    swipe.move_by(Vec2::ZERO, start);
                }
                self.swipe = Some(swipe);
                // It may have stopped something.
                self.report_scrolling();
                self.report_scroll_phase(tag, ScrollPhase::DragStart);
            }
            // What's under a mouse that selects is another text now.
            self.drag_text();
            self.window.request_redraw();
        }
        if is_drag && let Some(swipe) = &mut self.swipe {
            swipe.move_by(-delta, now);
            self.pull = None;
        } else if is_drag {
            self.start_pull(delta);
        }
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
            && let Some(swipe) = self.swipe.take()
        {
            self.end_swipe(swipe, now);
        }
    }

    fn end_swipe(&mut self, swipe: Swipe, now: Instant) {
        let tag = swipe.tag;
        let velocity = if cfg!(target_os = "macos") {
            // It goes on sending movements by itself.
            Vec2::ZERO
        } else {
            swipe.velocity(now)
        };
        let thrown = self.pointer.position().map_or_else(Vec::new, |position| {
            self.tree.throw(position, velocity, now)
        });
        self.report_swipe_end(tag, &thrown);
    }

    /// Has to be called with the first view that a swipe scrolled, and those that go on.
    pub(super) fn report_swipe_end(&mut self, tag: i32, thrown: &[Throw]) {
        self.report_scrolling();
        if let Some(scroll) = self.tree.scroll_offset(tag) {
            let (velocity, target) = thrown
                .iter()
                .find(|throw| throw.tag == tag)
                .map_or((Vec2::ZERO, scroll), |throw| (throw.velocity, throw.target));
            // React Native has it in milliseconds.
            self.runtime.scroll_let_go(
                tag,
                offset(scroll),
                offset(velocity / 1000.0),
                offset(target),
            );
        }
        for throw in thrown {
            self.report_scroll_phase(throw.tag, ScrollPhase::MomentumStart);
            self.window.request_redraw();
        }
    }

    pub(super) fn report_scroll_phase(&self, tag: i32, phase: ScrollPhase) {
        if let Some(scroll) = self.tree.scroll_offset(tag) {
            self.runtime.scroll_phase(tag, phase, offset(scroll));
        }
    }

    pub(super) fn report_scrolling(&mut self) {
        for (tag, scroll) in self.tree.take_scrolled() {
            self.runtime.scrolled(tag, offset(scroll));
        }
        for tag in self.tree.take_arrived() {
            self.report_scroll_phase(tag, ScrollPhase::MomentumEnd);
        }
    }
}

fn offset(scroll: Vec2) -> Offset {
    Offset {
        x: scroll.x as f32,
        y: scroll.y as f32,
    }
}
