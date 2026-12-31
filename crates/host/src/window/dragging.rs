//! Files that another app drags over the window.

use std::path::PathBuf;

use kurbo::Point;
use native::clipboard::Format;
use runtime::{DragAction, DragEvent};
use winit::{
    data_transfer::{DataTransferId, TypedData},
    dpi::PhysicalPosition,
    event_loop::{ActiveEventLoop, AsyncRequestSerial, DndAction},
};

use super::OpenWindow;
use crate::{clipboard, delegate::Wake, files};

pub(super) struct Drag {
    id: DataTransferId,
    files: Files,
    position: Option<Point>,
    /// The view that they would be dropped on. The app knows that they're over it.
    target: Option<i32>,
}

/// Links look the same as files until their addresses are there.
enum Files {
    Asked(AsyncRequestSerial),
    Known(Vec<PathBuf>),
}

impl OpenWindow {
    /// The system shows that nothing can be dropped, until a view takes it.
    pub fn enter_drag(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        position: Option<PhysicalPosition<f64>>,
    ) {
        if let Some(last) = &self.drag {
            self.leave_drag(last.id);
        }
        // It has none if it's something else.
        let mut requests = clipboard::hints(Format::Files)
            .iter()
            .filter_map(|hint| event_loop.fetch_data_transfer(id, hint).ok());
        self.drag = requests.next().map(|serial| Drag {
            id,
            files: Files::Asked(serial),
            position: position.map(|position| self.position(position)),
            target: None,
        });
    }

    /// Takes what the event loop got from another app, if it was asked for here.
    pub fn receive_drag(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        serial: AsyncRequestSerial,
        data: &dyn TypedData,
    ) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        if !matches!(drag.files, Files::Asked(asked) if asked == serial) {
            return;
        }
        let paths: Vec<_> = match data.try_as_uris() {
            Ok(addresses) => files::paths(&addresses).collect(),
            Err(error) => {
                eprintln!("warning: failed to read what's dragged: {error}");
                Vec::new()
            }
        };
        if paths.is_empty() {
            self.drag = None;
            return;
        }
        drag.files = Files::Known(paths);
        self.answer_drag(event_loop);
    }

    pub fn move_drag(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        position: PhysicalPosition<f64>,
    ) {
        let position = self.position(position);
        if let Some(drag) = self.drag.as_mut().filter(|drag| drag.id == id) {
            drag.position = Some(position);
            self.answer_drag(event_loop);
        }
    }

    /// It left the window, or the user cancelled it.
    pub fn leave_drag(&mut self, id: DataTransferId) {
        if let Some(drag) = self.drag.take_if(|drag| drag.id == id)
            && let Some(target) = drag.target
        {
            self.report_drag(DragAction::Leave, target, drag.position);
        }
    }

    pub fn drop_files(&mut self, id: DataTransferId) {
        // Views may have moved since the mouse did.
        self.find_drop_target();
        let Some(drag) = self.drag.take_if(|drag| drag.id == id) else {
            return;
        };
        let (Some(target), Files::Known(paths)) = (drag.target, drag.files) else {
            return;
        };
        let (blobs, proxy) = (self.runtime.blobs().clone(), self.proxy.clone());
        // The disk may be slow.
        self.reading.run(move || {
            let (directories, paths): (Vec<_>, Vec<_>) =
                paths.into_iter().partition(|path| path.is_dir());
            let files = paths.into_iter();
            let directories = directories.iter();
            proxy.send(Wake::Dropped(DragEvent {
                files: files.filter_map(|path| files::add(path, &blobs)).collect(),
                directories: directories
                    .filter_map(|path| files::directory(path))
                    .collect(),
                ..drag_event(DragAction::Drop, target, drag.position)
            }));
        });
    }

    /// Tells the system whether the files can be dropped where the mouse is.
    fn answer_drag(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !self.find_drop_target() {
            return;
        }
        let Some(drag) = &self.drag else {
            return;
        };
        // The other app keeps its files.
        let actions: &[_] = match drag.target {
            Some(_) => &[DndAction::Copy],
            None => &[],
        };
        // It fails only if the drag is over.
        let _ = event_loop.set_valid_dnd_actions(drag.id, actions);
    }

    /// Returns whether it's another one, which the app is told.
    fn find_drop_target(&mut self) -> bool {
        let Some(drag) = &self.drag else {
            return false;
        };
        let has_app = self.problem.is_none() && self.paused.is_none();
        let area = self.size().to_rect();
        let target = drag
            .position
            .filter(|position| has_app && area.contains(*position))
            .filter(|_| matches!(drag.files, Files::Known(_)))
            .and_then(|position| self.tree.drop_target(position));
        if target == drag.target {
            return false;
        }
        if let Some(last) = drag.target {
            self.report_drag(DragAction::Leave, last, drag.position);
        }
        if let Some(target) = target {
            self.report_drag(DragAction::Enter, target, drag.position);
        }
        if let Some(drag) = &mut self.drag {
            drag.target = target;
        }
        true
    }

    fn report_drag(&self, action: DragAction, target: i32, position: Option<Point>) {
        self.runtime.drag(&drag_event(action, target, position));
    }
}

fn drag_event(action: DragAction, target: i32, position: Option<Point>) -> DragEvent {
    let position = position.unwrap_or_default();
    DragEvent {
        action,
        target,
        x: position.x as f32,
        y: position.y as f32,
        files: Vec::new(),
        directories: Vec::new(),
    }
}
