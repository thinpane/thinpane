use kurbo::Point;
use runtime::{Touch, TouchPhase};

use crate::tree::{Target, ViewTree};

/// Turns presses of the mouse's main button into touches, which is how React
/// Native knows about presses.
#[derive(Default)]
pub struct Pointer {
    position: Point,
    pressed: Option<Target>,
}

impl Pointer {
    pub fn move_to(&mut self, position: Point) -> Option<Touch> {
        self.position = position;
        self.touch(TouchPhase::Move)
    }

    pub fn press(&mut self, tree: &ViewTree) -> Option<Touch> {
        self.pressed = tree.hit_test(self.position);
        self.touch(TouchPhase::Start)
    }

    pub fn position(&self) -> Point {
        self.position
    }

    pub fn release(&mut self) -> Option<Touch> {
        let touch = self.touch(TouchPhase::End);
        self.pressed = None;
        touch
    }

    pub fn cancel(&mut self) -> Option<Touch> {
        let touch = self.touch(TouchPhase::Cancel);
        self.pressed = None;
        touch
    }

    fn touch(&self, phase: TouchPhase) -> Option<Touch> {
        let target = self.pressed?;
        let local = target.from_window * self.position;
        Some(Touch {
            phase,
            target: target.tag,
            x: self.position.x as f32,
            y: self.position.y as f32,
            local_x: local.x as f32,
            local_y: local.y as f32,
        })
    }
}
