//! Fingers on a touchscreen, which React Native hears of like of the mouse: as pointer
//! events, and as touches.

use std::time::{Duration, Instant};

use kurbo::{Point, Vec2};
use runtime::{Modifiers, PointerAction, PointerEvent, Runtime, Touch, TouchPhase};
use winit::event::DeviceId;

use crate::{
    input::{Clicks, MAIN, pointer_event, touch},
    swipe::Swipe,
    tree::{Target, ViewTree},
};

/// How far a finger has to move to scroll instead of pressing.
const SCROLL_DISTANCE: f64 = 8.0;

/// How far apart taps can be to count as one double tap.
pub const DOUBLE_TAP_DISTANCE: f64 = 20.0;

/// How long a finger has to stay for the menu of a text.
const HOLD_TIME: Duration = Duration::from_millis(500);

/// What the system calls a finger.
pub type FingerId = (DeviceId, u64);

/// Those that press something in the app, or scroll it.
#[derive(Default)]
pub struct Fingers {
    down: Vec<Finger>,
    taps: Clicks,
}

/// What a finger did until it was lifted.
pub enum Lifted {
    /// It scrolled, and no other finger does that with the same view.
    Swipe(Swipe),
    Tap {
        target: Option<Target>,
        position: Point,
        /// How many there were in a row.
        count: u32,
    },
}

enum Use {
    Press,
    Scroll(Swipe),
    /// It opened a menu, and nothing is left to do.
    Done,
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
    is_for: Use,
    /// When it has been held, while it's the only one and hasn't moved.
    hold: Option<Instant>,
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
        for other in &mut self.down {
            other.hold = None;
        }
        let is_primary = self.down.is_empty();
        let finger = Finger {
            id,
            number: self.free_number(),
            is_primary,
            start: position,
            position,
            pressed: tree.hit_test(position),
            is_for: Use::Press,
            hold: is_primary.then(|| Instant::now() + HOLD_TIME),
        };
        finger.report(
            PointerAction::Down,
            finger.pressed,
            modifiers,
            tree,
            runtime,
        );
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
        if finger.has_moved() {
            finger.hold = None;
        }
        let mut started = None;
        if matches!(finger.is_for, Use::Press) {
            if let Some((tag, start)) = finger.scrolled(tree, runtime) {
                finger.cancel(modifiers, tree, runtime);
                finger.is_for = Use::Scroll(Swipe::new(tag));
                delta = start;
                started = Some(tag);
            } else {
                let target = tree.hit_test(position);
                finger.report(PointerAction::Move, target, modifiers, tree, runtime);
                finger.touch(TouchPhase::Move, runtime);
            }
        }
        let tag = finger.scrolled_view()?;
        // With several fingers on a view, it follows the first.
        let is_first = !self.down[..index].iter().any(|finger| finger.scrolls(tag));
        if is_first && let Use::Scroll(swipe) = &mut self.down[index].is_for {
            tree.drag(tag, delta);
            swipe.move_by(delta, Instant::now());
        }
        started.filter(|_| self.count(tag) == 1)
    }

    /// When a finger will have been held.
    pub fn next_hold(&self) -> Option<Instant> {
        self.down.iter().find_map(|finger| finger.hold)
    }

    /// Where a finger has been held, if that's so by now. It's only so once.
    pub fn take_held(&mut self, now: Instant) -> Option<(FingerId, Point)> {
        let mut fingers = self.down.iter_mut();
        fingers.find_map(|finger| {
            finger.hold.take_if(|hold| *hold <= now)?;
            Some((finger.id, finger.position))
        })
    }

    /// Lets a finger do nothing more until it's lifted.
    pub fn finish(
        &mut self,
        id: FingerId,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        if let Some(finger) = self.down.iter_mut().find(|finger| finger.id == id) {
            finger.cancel(modifiers, tree, runtime);
            finger.is_for = Use::Done;
        }
    }

    pub fn release(
        &mut self,
        id: FingerId,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) -> Option<Lifted> {
        let finger = self.take(id)?;
        match finger.is_for {
            Use::Press => {}
            Use::Scroll(swipe) => {
                return (self.count(swipe.tag) == 0).then_some(Lifted::Swipe(swipe));
            }
            Use::Done => return None,
        }
        let position = finger.position;
        let target = tree.hit_test(position);
        let is_same = target.map(|target| target.tag) == finger.pressed.map(|pressed| pressed.tag);
        finger.report(PointerAction::Up, target, modifiers, tree, runtime);
        let clicked = target.and_then(|target| target.clicked(finger.pressed));
        if finger.is_primary && clicked.is_some() {
            finger.report(PointerAction::Click, clicked, modifiers, tree, runtime);
        }
        finger.touch(TouchPhase::End, runtime);
        (finger.is_primary && is_same && !finger.has_moved()).then(|| Lifted::Tap {
            target,
            position,
            count: self.taps.add(position, DOUBLE_TAP_DISTANCE),
        })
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
        if matches!(finger.is_for, Use::Press) {
            finger.cancel(modifiers, tree, runtime);
        }
        finger.scrolled_view().filter(|tag| self.count(*tag) == 0)
    }

    /// Whether it scrolls something.
    pub fn scrolls(&self, id: FingerId) -> bool {
        let mut fingers = self.down.iter();
        fingers.any(|finger| finger.id == id && finger.scrolled_view().is_some())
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

    /// The view that it scrolls already.
    fn scrolled_view(&self) -> Option<i32> {
        match &self.is_for {
            Use::Scroll(swipe) => Some(swipe.tag),
            _ => None,
        }
    }

    fn scrolls(&self, tag: i32) -> bool {
        self.scrolled_view() == Some(tag)
    }

    /// Whether it's too far from where it started to be a tap.
    fn has_moved(&self) -> bool {
        self.start.distance(self.position) >= SCROLL_DISTANCE
    }

    fn cancel(&self, modifiers: Modifiers, tree: &ViewTree, runtime: &Runtime) {
        let target = tree.hit_test(self.position);
        self.report(PointerAction::Cancel, target, modifiers, tree, runtime);
        self.touch(TouchPhase::Cancel, runtime);
    }

    fn report(
        &self,
        action: PointerAction,
        target: Option<Target>,
        modifiers: Modifiers,
        tree: &ViewTree,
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
            ..pointer_event(action, target, tree, self.position)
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
