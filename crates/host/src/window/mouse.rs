//! What the mouse does, except for its wheel.

use std::time::Instant;

use kurbo::Point;
use text::Unit;
use winit::event::MouseButton;

use super::{OpenWindow, title_bar::TitleBarPress};
use crate::{clipboard::Board, delegate::Place};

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
        self.move_mouse(position);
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
        if button == MouseButton::Left {
            self.press_text();
            self.title_bar_press = TitleBarPress::Possible;
        }
        let Some(position) = self.pointer.position() else {
            return;
        };
        if button == MouseButton::Middle && cfg!(target_os = "linux") {
            self.paste(Board::Selection, Place::Point(position));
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
