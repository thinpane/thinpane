//! What fingers on a touchscreen do.

use kurbo::Point;
use winit::{
    dpi::LogicalPosition,
    event::{Touch, TouchPhase},
};

use super::OpenWindow;
use crate::menu::Pressed;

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
        // JavaScript looks up where the pressed view is.
        self.report_scrolling();
        let modifiers = self.pointer.modifiers();
        let (tree, runtime) = (&self.tree, &self.runtime);
        match touch.phase {
            TouchPhase::Started => self.fingers.press(id, position, modifiers, tree, runtime),
            TouchPhase::Moved => self.fingers.move_to(id, position, modifiers, tree, runtime),
            TouchPhase::Ended => self.fingers.release(id, modifiers, tree, runtime),
            TouchPhase::Cancelled => self.fingers.cancel(id, modifiers, tree, runtime),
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
