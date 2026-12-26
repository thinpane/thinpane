//! Fingers on a touchscreen, which React Native hears of like of the mouse: as pointer
//! events, and as touches.

use std::time::Instant;

use kurbo::{Point, Vec2};
use runtime::{Modifiers, PointerAction, PointerEvent, Runtime, Touch, TouchPhase};
use winit::event::DeviceId;

use crate::{
    input::{MAIN, pointer_event, touch},
    swipe::Swipe,
    tree::{Target, ViewTree},
};

/// How far a finger has to move to scroll instead of pressing.
const SCROLL_DISTANCE: f64 = 8.0;

/// What the system calls a finger.
pub type FingerId = (DeviceId, u64);

/// Those that press something in the app, or scroll it.
#[derive(Default)]
pub struct Fingers {
    down: Vec<Finger>,
}

struct Finger {
    id: FingerId,
    /// What React Native calls it, which expects small numbers.
    number: i32,
    /// Whether no other finger was there before.
    is_primary: bool,
    start: Point,
    position: Point,
    /// What it went down on.
    pressed: Option<Target>,
    /// Once it scrolls a view, and presses nothing any more.
    swipe: Option<Swipe>,
}

impl Fingers {
    pub fn contains(&self, id: FingerId) -> bool {
        self.down.iter().any(|finger| finger.id == id)
    }

    pub fn press(
        &mut self,
        id: FingerId,
        position: Point,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        let finger = Finger {
            id,
            number: self.free_number(),
            is_primary: self.down.is_empty(),
            start: position,
            position,
            pressed: tree.hit_test(position),
            swipe: None,
        };
        finger.report(PointerAction::Down, finger.pressed, modifiers, runtime);
        finger.touch(TouchPhase::Start, runtime);
        self.down.push(finger);
    }

    /// Returns the view that starts to scroll with this, if there's one.
    pub fn move_to(
        &mut self,
        id: FingerId,
        position: Point,
        modifiers: Modifiers,
        tree: &mut ViewTree,
        runtime: &Runtime,
    ) -> Option<i32> {
        let index = self.down.iter().position(|finger| finger.id == id)?;
        let finger = &mut self.down[index];
        // The content follows the finger, so it scrolls the other way.
        let mut delta = finger.position - position;
        finger.position = position;
        let mut started = None;
        if finger.swipe.is_none() {
            if let Some((tag, start)) = finger.scrolled(tree, runtime) {
                finger.cancel(modifiers, tree, runtime);
                finger.swipe = Some(Swipe::new(tag));
                delta = start;
                started = Some(tag);
            } else {
                let target = tree.hit_test(position);
                finger.report(PointerAction::Move, target, modifiers, runtime);
                finger.touch(TouchPhase::Move, runtime);
                return None;
            }
        }
        let tag = finger.swipe.as_ref()?.tag;
        // With several fingers on a view, it follows the first.
        let is_first = !self.down[..index].iter().any(|finger| finger.scrolls(tag));
        if is_first && let Some(swipe) = &mut self.down[index].swipe {
            tree.drag(tag, delta);
            swipe.move_by(delta, Instant::now());
        }
        started.filter(|_| self.count(tag) == 1)
    }

    /// Returns how it scrolled, if no other finger does that with the same view.
    pub fn release(
        &mut self,
        id: FingerId,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) -> Option<Swipe> {
        let finger = self.take(id)?;
        if let Some(swipe) = finger.swipe {
            return Some(swipe).filter(|swipe| self.count(swipe.tag) == 0);
        }
        let target = tree.hit_test(finger.position);
        finger.report(PointerAction::Up, target, modifiers, runtime);
        if finger.is_primary
            && target.is_some()
            && target.map(|target| target.tag) == finger.pressed.map(|pressed| pressed.tag)
        {
            finger.report(PointerAction::Click, target, modifiers, runtime);
        }
        finger.touch(TouchPhase::End, runtime);
        None
    }

    /// Returns the view that it scrolled, if no other finger does that.
    pub fn cancel(
        &mut self,
        id: FingerId,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) -> Option<i32> {
        let finger = self.take(id)?;
        if let Some(swipe) = finger.swipe {
            return Some(swipe.tag).filter(|tag| self.count(*tag) == 0);
        }
        finger.cancel(modifiers, tree, runtime);
        None
    }

    /// Whether it scrolls something.
    pub fn scrolls(&self, id: FingerId) -> bool {
        let mut fingers = self.down.iter();
        fingers.any(|finger| finger.id == id && finger.swipe.is_some())
    }

    pub fn ids(&self) -> Vec<FingerId> {
        self.down.iter().map(|finger| finger.id).collect()
    }

    /// How many fingers scroll a view.
    fn count(&self, tag: i32) -> usize {
        let fingers = self.down.iter();
        fingers.filter(|finger| finger.scrolls(tag)).count()
    }

    fn take(&mut self, id: FingerId) -> Option<Finger> {
        let index = self.down.iter().position(|finger| finger.id == id)?;
        Some(self.down.remove(index))
    }

    /// The lowest, as zero is the mouse.
    fn free_number(&self) -> i32 {
        let is_free = |number: &i32| self.down.iter().all(|finger| finger.number != *number);
        (1..).find(is_free).expect("there are fewer fingers")
    }
}

impl Finger {
    /// The view that it scrolls from now on, and by how much already, once it has moved far
    /// enough in a direction where there's one.
    fn scrolled(&self, tree: &ViewTree, runtime: &Runtime) -> Option<(i32, Vec2)> {
        let moved = self.start - self.position;
        let moved = if moved.x.abs() > moved.y.abs() {
            Vec2::new(moved.x, 0.0)
        } else {
            Vec2::new(0.0, moved.y)
        };
        // The content doesn't jump by what it took to find out.
        let rest = moved.hypot() - SCROLL_DISTANCE;
        if rest < 0.0 {
            return None;
        }
        let tag = tree.find_scrollable(self.pressed?.tag, moved, runtime.scroll_blocker())?;
        Some((tag, moved.normalize() * rest))
    }

    fn scrolls(&self, tag: i32) -> bool {
        self.swipe.as_ref().is_some_and(|swipe| swipe.tag == tag)
    }

    fn cancel(&self, modifiers: Modifiers, tree: &ViewTree, runtime: &Runtime) {
        let target = tree.hit_test(self.position);
        self.report(PointerAction::Cancel, target, modifiers, runtime);
        self.touch(TouchPhase::Cancel, runtime);
    }

    fn report(
        &self,
        action: PointerAction,
        target: Option<Target>,
        modifiers: Modifiers,
        runtime: &Runtime,
    ) {
        // It counts as the main button, which isn't held any more once the finger is gone.
        let (button, buttons) = match action {
            PointerAction::Down => (MAIN, 1),
            PointerAction::Move => (-1, 1),
            PointerAction::Up | PointerAction::Click => (MAIN, 0),
            _ => (-1, 0),
        };
        runtime.pointer(PointerEvent {
            finger: self.number,
            is_primary: self.is_primary,
            button,
            buttons,
            modifiers,
            ..pointer_event(action, target, self.position)
        });
    }

    fn touch(&self, phase: TouchPhase, runtime: &Runtime) {
        if let Some(target) = self.pressed {
            runtime.touch(Touch {
                finger: self.number,
                ..touch(phase, target, self.position)
            });
        }
    }
}
