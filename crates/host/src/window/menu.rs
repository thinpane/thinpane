//! Opening and using the menu of a text.

use kurbo::{Point, Size};
use runtime::{ColorScheme, LayoutDirection};
use winit::{dpi::LogicalSize, event::MouseButton};

use super::OpenWindow;
use crate::menu::{Look, Menu, Pressed};

impl OpenWindow {
    /// Opens the menu of the text that was pressed or has the focus, at a point in the
    /// window.
    pub(super) fn open_menu(&mut self, at: Point) {
        self.tree.interrupt_composing();
        if let Some((text, offer)) = self.tree.menu() {
            let scale = self.window.scale_factor();
            let size: LogicalSize<f64> = self.window.inner_size().to_logical(scale);
            let look = Look {
                is_dark: self.color_scheme.unwrap_or(self.system_color_scheme) == ColorScheme::Dark,
                font_scale: self.metrics.font_scale,
                scale,
                is_mirrored: self.metrics.direction != LayoutDirection::LeftToRight,
            };
            let size = Size::new(size.width, size.height);
            self.menu = Some(Menu::new(text, at, size, offer, self.runtime.text(), look));
            self.pointer.reset_cursor(&self.window);
        }
        self.report_text();
    }

    pub(super) fn open_menu_at_cursor(&mut self) {
        if let Some(cursor) = self.tree.cursor_area() {
            self.open_menu(Point::new(cursor.x0, cursor.y1));
            if let Some(menu) = &mut self.menu {
                menu.highlight_first();
            }
        }
    }

    pub(super) fn close_menu(&mut self) {
        let Some(menu) = self.menu.take() else {
            return;
        };
        // Nothing else heard of the mouse meanwhile.
        if let Some(position) = menu.mouse {
            self.pointer.move_to(position, &self.tree, &self.runtime);
        }
        self.update_input_method();
        self.window.request_redraw();
    }

    pub(super) fn use_menu(&mut self, pressed: Pressed) {
        match pressed {
            Pressed::Nothing => self.window.request_redraw(),
            Pressed::Close => self.close_menu(),
            Pressed::Pick(edit) => {
                self.close_menu();
                self.edit_text(&edit, false);
                self.report_text();
            }
        }
    }

    /// Returns whether a menu is open that keeps the mouse button for itself.
    pub(super) fn press_on_menu(&mut self, button: MouseButton) -> bool {
        let Some(menu) = &self.menu else {
            return false;
        };
        let position = menu.mouse.or(self.pointer.position());
        if position.is_some_and(|position| menu.contains(position)) {
            return true;
        }
        self.close_menu();
        // That one can open another right away.
        button != MouseButton::Right
    }

    /// Picks what's under the mouse.
    pub(super) fn release_on_menu(&mut self) {
        if let Some(menu) = &self.menu
            && let Some(edit) = menu.mouse.and_then(|position| menu.pick_at(position))
        {
            self.use_menu(Pressed::Pick(edit));
        }
    }
}
