//! Title bars that apps draw themselves.

use kurbo::Point;
#[cfg(target_os = "macos")]
use winit::platform::macos::WindowAttributesMacOS;
#[cfg(target_os = "windows")]
use winit::platform::windows::WindowAttributesWindows;
use winit::{
    dpi::LogicalPosition,
    window::{Window, WindowAttributes},
};

use super::OpenWindow;

/// How wide the buttons that macOS puts on the left are, with the space around them.
const MACOS_BUTTONS: u32 = 78;

/// Whether the last press is on the app's title bar, which only the app knows.
#[derive(Default, PartialEq, Eq)]
pub enum TitleBarPress {
    #[default]
    None,
    /// The app hasn't said so yet.
    Possible,
    /// It's held there, so that the window moves with the mouse.
    Held,
}

/// Opens the window without the system's title bar.
pub fn hide(attributes: WindowAttributes) -> WindowAttributes {
    #[cfg(target_os = "macos")]
    return attributes.with_platform_attributes(Box::new(
        WindowAttributesMacOS::default()
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true),
    ));
    #[cfg(target_os = "windows")]
    return attributes
        .with_decorations(false)
        .with_platform_attributes(Box::new(
            WindowAttributesWindows::default().with_undecorated_shadow(true),
        ));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    attributes.with_decorations(false)
}

/// Shows or hides the system's title bar.
pub fn show(window: &dyn Window, is_shown: bool) {
    // There, the window can always be moved and closed.
    if !cfg!(target_os = "macos") {
        window.set_decorations(is_shown);
    }
}

/// How much of the left of the title bar the system's buttons cover.
pub fn inset(is_custom: bool, is_full_screen: bool) -> u32 {
    if cfg!(target_os = "macos") && is_custom && !is_full_screen {
        MACOS_BUTTONS
    } else {
        0
    }
}

impl OpenWindow {
    /// The app says that the last press was on its title bar.
    pub(super) fn press_title_bar(&mut self) {
        let is_possible = self.title_bar_press == TitleBarPress::Possible;
        self.title_bar_press = TitleBarPress::None;
        if !is_possible || self.window.fullscreen().is_some() {
            return;
        }
        let pressed = self.pointer.pressed();
        if pressed.is_some_and(|target| self.tree.is_text_pressed(target.tag)) {
            return;
        }
        if self.pointer.clicks().is_multiple_of(2) {
            self.window.set_maximized(!self.window.is_maximized());
        } else if pressed.is_some() {
            self.title_bar_press = TitleBarPress::Held;
        }
    }

    /// Has to be called when the mouse moved. From then on, the system moves the window,
    /// which some only do right after such an event.
    pub(super) fn drag_window(&mut self) {
        if self.title_bar_press == TitleBarPress::Held
            && self.pointer.pressed().is_some()
            && self.pointer.is_dragged()
        {
            self.title_bar_press = TitleBarPress::None;
            // The system keeps the release for itself.
            self.pointer.cancel(&self.tree, &self.runtime);
            if let Err(error) = self.window.drag_window() {
                eprintln!("failed to move the window: {error}");
            }
        }
    }

    pub(super) fn show_window_menu(&self) {
        // The press may have opened a menu of ours.
        if self.menu.is_none()
            && let Some(position) = self.pointer.position()
        {
            let Point { x, y } = position + self.surroundings.origin();
            self.window
                .show_window_menu(LogicalPosition::new(x, y).into());
        }
    }
}
