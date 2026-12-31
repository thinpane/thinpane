//! Resizes windows from their edges, where the system only does with its own title bar.

use kurbo::{Point, Size, Vec2};
use winit::{event::MouseButton, window::ResizeDirection};

use super::OpenWindow;
use crate::input::Frame;

/// How deep the edges are inside the window. On Linux, they are in the shadow around it, if
/// it has one there.
const EDGE: f64 = 5.0;

/// How far from a corner it does in both directions.
const CORNER: f64 = 12.0;

impl OpenWindow {
    /// Notices whether the mouse is on an edge or our title bar. Has to be called when it
    /// moved, or when the window has changed.
    pub(super) fn find_frame(&mut self) {
        let is_resizable = !self.has_system_frame()
            // There, windows always have edges of the system.
            && !cfg!(target_os = "macos")
            && !self.state.is_maximized
            && !self.state.is_full_screen;
        let depth = if cfg!(target_os = "linux") { 0.0 } else { EDGE };
        // Our title bar is a part of the window too.
        let bar = Vec2::new(0.0, self.surroundings.title_bar());
        let size = self.size() + bar.to_size();
        let position = self.pointer.position();
        let edge = position
            .filter(|_| is_resizable)
            .and_then(|position| edge_at(position + bar, size, depth));
        let is_on_bar = self.title_bar.is_pressed()
            || position.is_some_and(|position| position.y < 0.0 && bar.y > 0.0);
        self.pointer.set_frame(match edge {
            Some(edge) if !self.title_bar.is_pressed() => Some(Frame::Edge(edge)),
            _ => is_on_bar.then_some(Frame::TitleBar),
        });
        self.hover_default_title_bar();
    }

    /// Returns whether the mouse button is for an edge.
    pub(super) fn press_on_edge(&mut self, button: MouseButton) -> bool {
        let Some(Frame::Edge(edge)) = self.pointer.frame() else {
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
