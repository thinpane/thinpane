use kurbo::Point;
use runtime::{Modifiers, MouseAction, MouseEvent, Runtime, Touch, TouchPhase};
use winit::event::MouseButton;

use crate::tree::{Target, ViewTree};

/// The mouse, which React Native hears of in two ways: as pointer events, and as
/// touches while the main button is held, which is how it knows about presses.
#[derive(Default)]
pub struct Pointer {
    position: Point,
    is_inside: bool,
    /// The buttons that are held, as bits like on the web.
    buttons: i32,
    modifiers: Modifiers,
    /// The last view that was reported to be under it.
    hovered: Option<i32>,
    /// Where the main button went down.
    pressed: Option<Target>,
}

impl Pointer {
    /// The same mouse, for an app that hasn't heard of it.
    pub fn for_new_app(&self) -> Self {
        Self {
            position: self.position,
            is_inside: self.is_inside,
            modifiers: self.modifiers,
            ..Self::default()
        }
    }

    /// Where it is in the window, if it's there.
    pub fn position(&self) -> Option<Point> {
        self.is_inside.then_some(self.position)
    }

    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    pub fn move_to(&mut self, position: Point, tree: &ViewTree, runtime: &Runtime) {
        self.position = position;
        self.is_inside = true;
        self.report_move(self.target(tree), -1, runtime);
        self.touch(TouchPhase::Move, runtime);
    }

    /// Notices when the view under it is another, because views have moved.
    pub fn follow_views(&mut self, tree: &ViewTree, runtime: &Runtime) {
        let target = self.target(tree);
        if target.map(|target| target.tag) != self.hovered {
            self.report_move(target, -1, runtime);
        }
    }

    pub fn leave(&mut self, tree: &ViewTree, runtime: &Runtime) {
        self.is_inside = false;
        self.follow_views(tree, runtime);
    }

    pub fn press(&mut self, button: MouseButton, tree: &ViewTree, runtime: &Runtime) {
        let Some((button, bit)) = number(button) else {
            return;
        };
        let is_first = self.buttons == 0;
        self.buttons |= bit;
        let target = self.target(tree);
        if is_first {
            self.report(MouseAction::Down, target, button, runtime);
        } else {
            self.report_move(target, button, runtime);
        }
        if button == MAIN {
            self.pressed = target;
            self.touch(TouchPhase::Start, runtime);
        }
    }

    pub fn release(&mut self, button: MouseButton, tree: &ViewTree, runtime: &Runtime) {
        // It may have been cancelled.
        let Some((button, bit)) = number(button).filter(|(_, bit)| self.buttons & bit != 0) else {
            return;
        };
        self.buttons &= !bit;
        let target = self.target(tree);
        if self.buttons == 0 {
            self.report(MouseAction::Up, target, button, runtime);
        } else {
            self.report_move(target, button, runtime);
        }
        if button == MAIN {
            let pressed = self.pressed.map(|pressed| pressed.tag);
            if target.is_some() && target.map(|target| target.tag) == pressed {
                self.report(MouseAction::Click, target, button, runtime);
            }
            self.touch(TouchPhase::End, runtime);
            self.pressed = None;
        }
        self.follow_views(tree, runtime);
    }

    /// Lets go of all buttons, because their releases may never come.
    pub fn cancel(&mut self, tree: &ViewTree, runtime: &Runtime) {
        if self.buttons != 0 {
            self.buttons = 0;
            self.report(MouseAction::Cancel, self.target(tree), -1, runtime);
            // This leaves all views too.
            self.hovered = None;
        }
        self.touch(TouchPhase::Cancel, runtime);
        self.pressed = None;
    }

    fn target(&self, tree: &ViewTree) -> Option<Target> {
        tree.hit_test(self.position()?)
    }

    fn report_move(&mut self, target: Option<Target>, button: i32, runtime: &Runtime) {
        // While a button is held, a view can follow the mouse anywhere.
        if target.is_some() || self.buttons != 0 {
            self.report(MouseAction::Move, target, button, runtime);
        } else if self.hovered.is_some() {
            self.report(MouseAction::Leave, target, button, runtime);
        }
    }

    fn report(
        &mut self,
        action: MouseAction,
        target: Option<Target>,
        button: i32,
        runtime: &Runtime,
    ) {
        self.hovered = target.map(|target| target.tag);
        let local = target.map_or(self.position, |target| target.from_window * self.position);
        runtime.mouse(MouseEvent {
            action,
            target: self.hovered.unwrap_or_default(),
            x: self.position.x as f32,
            y: self.position.y as f32,
            local_x: local.x as f32,
            local_y: local.y as f32,
            button,
            buttons: self.buttons,
            modifiers: self.modifiers,
        });
    }

    fn touch(&self, phase: TouchPhase, runtime: &Runtime) {
        let Some(target) = self.pressed else {
            return;
        };
        let local = target.from_window * self.position;
        runtime.touch(Touch {
            phase,
            target: target.tag,
            x: self.position.x as f32,
            y: self.position.y as f32,
            local_x: local.x as f32,
            local_y: local.y as f32,
        });
    }
}

const MAIN: i32 = 0;

/// The web's number for a button, and its bit among those that are held.
fn number(button: MouseButton) -> Option<(i32, i32)> {
    match button {
        MouseButton::Left => Some((MAIN, 1)),
        MouseButton::Middle => Some((1, 4)),
        MouseButton::Right => Some((2, 2)),
        MouseButton::Back => Some((3, 8)),
        MouseButton::Forward => Some((4, 16)),
        MouseButton::Other(_) => None,
    }
}
