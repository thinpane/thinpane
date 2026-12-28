//! Resizes windows from their edges, where the system only does with its own title bar.

use kurbo::{Point, Size};
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowExtWayland;
use winit::{event::MouseButton, window::ResizeDirection};

use super::OpenWindow;

/// How deep the edges are inside the window. On Wayland, they are in the shadow around it, if
/// it has one there.
const EDGE: f64 = 5.0;

/// How far from a corner it does in both directions.
const CORNER: f64 = 12.0;

impl OpenWindow {
    /// Notices whether the mouse is on an edge. Has to be called when it moved, or when the
    /// window has changed.
    pub(super) fn find_edge(&mut self) {
        let is_resizable = self.has_custom_title_bar
            // Then there's the system's title bar.
            && self.problem.is_none()
            // There, windows always have edges of the system.
            && !cfg!(target_os = "macos")
            && !self.state.is_maximized
            && !self.state.is_full_screen;
        let depth = if self.is_on_wayland() { 0.0 } else { EDGE };
        let size = self.size();
        let position = self.pointer.position().filter(|_| is_resizable);
        self.pointer
            .set_edge(position.and_then(|position| edge_at(position, size, depth)));
    }

    #[cfg(target_os = "linux")]
    fn is_on_wayland(&self) -> bool {
        self.window.tiled_edges().is_some()
    }

    #[cfg(not(target_os = "linux"))]
    fn is_on_wayland(&self) -> bool {
        false
    }

    /// Returns whether the mouse button is for an edge.
    pub(super) fn press_on_edge(&mut self, button: MouseButton) -> bool {
        let Some(edge) = self.pointer.edge() else {
            return false;
        };
        if button == MouseButton::Left
            && let Err(error) = self.window.drag_resize_window(edge)
        {
            eprintln!("failed to resize the window: {error}");
        }
        true
    }
}

/// The edge or corner at a position in a window, or around it.
fn edge_at(position: Point, size: Size, depth: f64) -> Option<ResizeDirection> {
    let left = position.x;
    let right = size.width - position.x;
    let top = position.y;
    let bottom = size.height - position.y;
    if left.min(right).min(top).min(bottom) >= depth {
        return None;
    }
    let is_west = left < CORNER;
    let is_east = right < CORNER;
    Some(if top < CORNER && is_west {
        ResizeDirection::NorthWest
    } else if top < CORNER && is_east {
        ResizeDirection::NorthEast
    } else if bottom < CORNER && is_west {
        ResizeDirection::SouthWest
    } else if bottom < CORNER && is_east {
        ResizeDirection::SouthEast
    } else if is_west {
        ResizeDirection::West
    } else if is_east {
        ResizeDirection::East
    } else if top < CORNER {
        ResizeDirection::North
    } else {
        ResizeDirection::South
    })
}
