//! What the mouse does, except for its wheel.

use std::time::Instant;

use kurbo::Point;
use thinpane_runtime::Modifiers;
use thinpane_text::Unit;
use winit::event::MouseButton;

use super::{OpenWindow, title_bar::TitleBarPress};
use crate::delegate::Place;

impl OpenWindow {
    pub(super) fn mouse_moved(&mut self, position: Point) {
        if let Some(menu) = &mut self.menu {
            if menu.move_mouse(Some(position)) {
                self.window.request_redraw();
            }
            return;
        }
        if self.tree.drag_scrollbar(position) {
            self.window.request_redraw();
            return;
        }
        let is_held = self.move_over_input(Some(position));
        self.move_mouse(position);
        if is_held {
            // Views around it aren't pressed then.
            self.pointer.select_text(&self.runtime);
            return;
        }
        self.drag_text();
        self.drag_window();
        self.drag_default_title_bar();
    }

    pub(super) fn mouse_left(&mut self) {
        if let Some(menu) = &mut self.menu
            && menu.move_mouse(None)
        {
            self.window.request_redraw();
        }
        self.move_over_input(None);
        self.cancel_pull();
        if self.title_bar.leave() {
            self.window.request_redraw();
        }
        self.pointer.leave(&self.tree, &self.runtime);
        self.touch_scrollbars();
    }

    pub(super) fn press_mouse(&mut self, button: MouseButton) {
        if let Some(position) = self.pointer.position() {
            self.tree.catch(position);
        }
        // JavaScript looks up where the pressed view is.
        self.report_scrolling();
        if self.press_on_menu(button)
            || self.press_on_edge(button)
            || self.press_default_title_bar(button)
            || self.press_on_scrollbar(button)
        {
            return;
        }
        self.pointer.press(button, &self.tree, &self.runtime);
        if self.press_input(button) {
            return;
        }
        if button == MouseButton::Left {
            self.press_text();
            self.title_bar_press = TitleBarPress::Possible;
        }
        let Some(position) = self.pointer.position() else {
            return;
        };
        #[cfg(target_os = "linux")]
        if button == MouseButton::Middle {
            self.paste_selection(Place::Point(position));
        }
        if button == MouseButton::Right && self.tree.press_for_menu(position, Unit::Character) {
            self.open_menu(position);
        }
    }

    pub(super) fn release_mouse(&mut self, button: MouseButton) {
        // JavaScript looks up where the pressed view is.
        self.report_scrolling();
        if button == MouseButton::Left && self.release_default_title_bar() {
            return;
        }
        if button == MouseButton::Left
            && let Some(position) = self.tree.release_scrollbar()
        {
            self.move_mouse(position);
            return;
        }
        if self.release_input(button) && button == MouseButton::Left {
            self.share_selection();
        }
        if button == MouseButton::Left
            && let Some(pressed) = self.pointer.pressed()
            && (self.tree.focused_field() == Some(pressed.tag)
                || self.tree.is_selecting(pressed.tag))
        {
            self.share_selection();
        }
        self.pointer.release(button, &self.tree, &self.runtime);
        if button == MouseButton::Left {
            self.release_on_menu();
        }
    }

    /// Tells a component's view under the mouse. Returns whether one holds it.
    pub(super) fn move_over_input(&mut self, position: Option<Point>) -> bool {
        let position = position.filter(|_| self.pointer.frame().is_none());
        self.tree.move_over_input(position, self.input_modifiers())
    }

    /// Returns whether a component's view has a use for the button.
    fn press_input(&mut self, button: MouseButton) -> bool {
        let Some((button, position)) = to_input(button).zip(self.pointer.position()) else {
            return false;
        };
        if self.pointer.target().is_none() {
            return false;
        }
        let clicks = if button == thinpane_native::MouseButton::Left {
            self.pointer.clicks()
        } else {
            1
        };
        let modifiers = self.input_modifiers();
        let is_used = self.tree.press_input(position, button, clicks, modifiers);
        self.report_text();
        is_used
    }

    fn release_input(&mut self, button: MouseButton) -> bool {
        let (position, modifiers) = (self.pointer.place_last(), self.input_modifiers());
        to_input(button).is_some_and(|button| self.tree.release_input(position, button, modifiers))
    }

    /// Taps a component's view. Returns whether there's one.
    pub(super) fn tap_input(&mut self, position: Point, count: u32) -> bool {
        let (button, modifiers) = (thinpane_native::MouseButton::Left, self.input_modifiers());
        self.tree.press_input(position, button, count, modifiers);
        let is_there = self.tree.release_input(position, button, modifiers);
        if is_there {
            self.report_text();
        }
        is_there
    }

    pub(super) fn input_modifiers(&self) -> thinpane_native::Modifiers {
        let Modifiers {
            ctrl,
            shift,
            alt,
            meta,
        } = self.pointer.modifiers();
        thinpane_native::Modifiers {
            shift,
            ctrl,
            alt,
            meta,
        }
    }

    pub(super) fn move_mouse(&mut self, position: Point) {
        self.pointer.place(position);
        self.find_frame();
        self.pointer.report_position(&self.tree, &self.runtime);
        self.pointer.update_cursor(&*self.window);
        self.touch_scrollbars();
    }

    /// Has to be called when the mouse moved.
    fn touch_scrollbars(&mut self) {
        let target = self.pointer.target();
        let is_new = self.tree.touch_scrollbars(target, Instant::now());
        if self.tree.hover_scrollbar(target, self.pointer.position()) || is_new {
            self.window.request_redraw();
        }
    }

    /// Returns whether the mouse button is for a scrollbar.
    fn press_on_scrollbar(&mut self, button: MouseButton) -> bool {
        // The others wait until it's let go.
        if self.tree.is_dragging_scrollbar() {
            return true;
        }
        let is_pressed = button == MouseButton::Left
            && self
                .pointer
                .position()
                .is_some_and(|position| self.tree.press_scrollbar(position));
        if is_pressed {
            self.window.request_redraw();
        }
        is_pressed
    }
}

/// The button for a component's view, if they hear of it.
fn to_input(button: MouseButton) -> Option<thinpane_native::MouseButton> {
    Some(match button {
        MouseButton::Left => thinpane_native::MouseButton::Left,
        MouseButton::Middle => thinpane_native::MouseButton::Middle,
        MouseButton::Right => thinpane_native::MouseButton::Right,
        _ => return None,
    })
}
