//! Fingers on a touchscreen, which React Native hears of like of the mouse: as pointer
//! events, and as touches.

use kurbo::Point;
use runtime::{Modifiers, PointerAction, PointerEvent, Runtime, Touch, TouchPhase};
use winit::event::DeviceId;

use crate::{
    input::{MAIN, pointer_event, touch},
    tree::{Target, ViewTree},
};

/// What the system calls a finger.
pub type FingerId = (DeviceId, u64);

/// Those that press something in the app.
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
    position: Point,
    /// Where it went down.
    pressed: Option<Target>,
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
            position,
            pressed: tree.hit_test(position),
        };
        finger.report(PointerAction::Down, finger.pressed, modifiers, runtime);
        finger.touch(TouchPhase::Start, runtime);
        self.down.push(finger);
    }

    pub fn move_to(
        &mut self,
        id: FingerId,
        position: Point,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        if let Some(finger) = self.down.iter_mut().find(|finger| finger.id == id) {
            finger.position = position;
            let target = tree.hit_test(position);
            finger.report(PointerAction::Move, target, modifiers, runtime);
            finger.touch(TouchPhase::Move, runtime);
        }
    }

    pub fn release(
        &mut self,
        id: FingerId,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        let Some(finger) = self.take(id) else {
            return;
        };
        let target = tree.hit_test(finger.position);
        finger.report(PointerAction::Up, target, modifiers, runtime);
        if finger.is_primary
            && target.is_some()
            && target.map(|target| target.tag) == finger.pressed.map(|pressed| pressed.tag)
        {
            finger.report(PointerAction::Click, target, modifiers, runtime);
        }
        finger.touch(TouchPhase::End, runtime);
    }

    pub fn cancel(
        &mut self,
        id: FingerId,
        modifiers: Modifiers,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        if let Some(finger) = self.take(id) {
            finger.cancel(modifiers, tree, runtime);
        }
    }

    pub fn cancel_all(&mut self, modifiers: Modifiers, tree: &ViewTree, runtime: &Runtime) {
        for finger in self.down.drain(..) {
            finger.cancel(modifiers, tree, runtime);
        }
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
