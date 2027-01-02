use std::time::{Duration, Instant};

use kurbo::Point;
use thinpane_runtime::{
    Cursor, Modifiers, PointerAction, PointerEvent, Runtime, Touch, TouchPhase,
};
use winit::{
    cursor::CursorIcon,
    event::MouseButton,
    window::{ResizeDirection, Window},
};

use crate::tree::{Target, ViewTree};

/// A part of the window that isn't the app's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Edge(ResizeDirection),
    TitleBar,
}

/// How long and how far apart presses can be to count as one double click.
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(400);
pub const DOUBLE_CLICK_DISTANCE: f64 = 5.0;

/// Presses in a row in the same place.
#[derive(Default)]
pub struct Clicks {
    /// When and where the last one was.
    last: Option<(Instant, Point)>,
    count: u32,
}

impl Clicks {
    /// Counts another one. It starts again if that's further away than `reach`, or too late.
    pub fn add(&mut self, position: Point, reach: f64) -> u32 {
        let now = Instant::now();
        let is_next = self.last.is_some_and(|(time, last)| {
            now.duration_since(time) <= DOUBLE_CLICK_TIME && last.distance(position) <= reach
        });
        self.count = if is_next { self.count + 1 } else { 1 };
        self.last = Some((now, position));
        self.count
    }
}

/// How far the mouse has to move to select text instead of pressing it.
pub const DRAG_DISTANCE: f64 = 4.0;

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
    /// Of the main button.
    clicks: Clicks,
    /// Whether the main button selects text, and presses nothing.
    selects_text: bool,
    /// What's under it.
    target: Option<Target>,
    /// The part of the window's frame that it's on. Then nothing is under it.
    frame: Option<Frame>,
    /// What it looks like.
    shown_cursor: Option<Cursor>,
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

    /// Where it was last in the window.
    pub fn place_last(&self) -> Point {
        self.position
    }

    /// Makes it look like the view under it wants.
    pub fn update_cursor(&mut self, window: &dyn Window) {
        let cursor = match self.frame {
            Some(Frame::Edge(edge)) => resize_cursor(edge),
            Some(Frame::TitleBar) => Cursor::Default,
            None => self.target.map_or(Cursor::Default, |target| target.cursor),
        };
        if self.shown_cursor.replace(cursor) != Some(cursor) {
            if let Some(icon) = icon(cursor) {
                window.set_cursor(icon.into());
            }
            window.set_cursor_visible(cursor != Cursor::None);
        }
    }

    /// Makes it look as usual, whatever is under it.
    pub fn reset_cursor(&mut self, window: &dyn Window) {
        self.target = None;
        self.frame = None;
        self.update_cursor(window);
    }

    /// What was under it when that was looked up last.
    pub fn target(&self) -> Option<Target> {
        self.target
    }

    /// The view the main button is held on.
    pub fn pressed(&self) -> Option<Target> {
        self.pressed
    }

    /// How many times in a row the main button was pressed in the same place.
    pub fn clicks(&self) -> u32 {
        self.clicks.count
    }

    /// Has to be called when the mouse moved after text was pressed that can be selected.
    /// Returns whether that selects, which starts a little away from there.
    pub fn select_text(&mut self, runtime: &Runtime) -> bool {
        if self.is_dragged() && !self.selects_text {
            self.touch(TouchPhase::Cancel, runtime);
            self.selects_text = true;
        }
        self.selects_text
    }

    /// Whether the main button is held and selects text.
    pub fn is_selecting(&self) -> bool {
        self.pressed.is_some() && self.selects_text
    }

    /// Whether the mouse has moved away from where the main button was pressed, which has to
    /// still be held.
    pub fn is_dragged(&self) -> bool {
        self.clicks
            .last
            .is_some_and(|(_, start)| start.distance(self.position) >= DRAG_DISTANCE)
    }

    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    pub fn frame(&self) -> Option<Frame> {
        self.frame
    }

    /// There's none while a button is held, as what it's held on follows the mouse anywhere.
    pub fn set_frame(&mut self, frame: Option<Frame>) {
        self.frame = frame.filter(|_| self.buttons == 0);
    }

    /// Has to be followed by [`Pointer::report_position`].
    pub fn place(&mut self, position: Point) {
        self.position = position;
        self.is_inside = true;
    }

    pub fn report_position(&mut self, tree: &ViewTree, runtime: &Runtime) {
        let target = self.find_target(tree);
        self.report_place(PointerAction::Move, target, -1, tree, runtime);
        self.touch(TouchPhase::Move, runtime);
    }

    /// Notices when the view under it is another, because views have moved.
    pub fn follow_views(&mut self, tree: &ViewTree, runtime: &Runtime) {
        let target = self.find_target(tree);
        if target.map(|target| target.touched()) != self.hovered {
            self.report_place(PointerAction::Enter, target, -1, tree, runtime);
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
        let target = self.find_target(tree);
        if is_first {
            self.report(PointerAction::Down, target, button, tree, runtime);
        } else {
            self.report_place(PointerAction::Move, target, button, tree, runtime);
        }
        if button == MAIN {
            self.clicks.add(self.position, DOUBLE_CLICK_DISTANCE);
            self.pressed = target;
            self.selects_text = false;
            self.touch(TouchPhase::Start, runtime);
        }
    }

    pub fn release(&mut self, button: MouseButton, tree: &ViewTree, runtime: &Runtime) {
        // It may have been cancelled.
        let Some((button, bit)) = number(button).filter(|(_, bit)| self.buttons & bit != 0) else {
            return;
        };
        self.buttons &= !bit;
        let target = self.find_target(tree);
        if self.buttons == 0 {
            self.report(PointerAction::Up, target, button, tree, runtime);
        } else {
            self.report_place(PointerAction::Move, target, button, tree, runtime);
        }
        if button == MAIN {
            let clicked = target.and_then(|target| target.clicked(self.pressed));
            if clicked.is_some() {
                self.report(PointerAction::Click, clicked, button, tree, runtime);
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
            let target = self.find_target(tree);
            self.report(PointerAction::Cancel, target, -1, tree, runtime);
            // This leaves all views too.
            self.hovered = None;
        }
        self.touch(TouchPhase::Cancel, runtime);
        self.pressed = None;
    }

    fn find_target(&mut self, tree: &ViewTree) -> Option<Target> {
        self.target = self
            .position()
            .filter(|_| self.frame.is_none())
            .and_then(|position| tree.hit_test(position));
        self.target
    }

    /// Reports a move or another view under it, or else that it's over none.
    fn report_place(
        &mut self,
        action: PointerAction,
        target: Option<Target>,
        button: i32,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        // While a button is held, a view can follow the mouse anywhere.
        if target.is_some() || self.buttons != 0 {
            self.report(action, target, button, tree, runtime);
        } else if self.hovered.is_some() {
            self.report(PointerAction::Leave, target, button, tree, runtime);
        }
    }

    fn report(
        &mut self,
        action: PointerAction,
        target: Option<Target>,
        button: i32,
        tree: &ViewTree,
        runtime: &Runtime,
    ) {
        self.hovered = target.map(|target| target.touched());
        runtime.pointer(PointerEvent {
            button,
            buttons: self.buttons,
            modifiers: self.modifiers,
            ..pointer_event(action, target, tree, self.position)
        });
    }

    fn touch(&self, phase: TouchPhase, runtime: &Runtime) {
        if let Some(target) = self.pressed.filter(|_| !self.selects_text) {
            runtime.touch(touch(phase, target, self.position));
        }
    }
}

/// Of a mouse without buttons, at a position in the window.
pub fn pointer_event(
    action: PointerAction,
    target: Option<Target>,
    tree: &ViewTree,
    position: Point,
) -> PointerEvent {
    let local = target.map_or(position, |target| target.from_window * position);
    PointerEvent {
        action,
        finger: 0,
        is_primary: true,
        target: target.map_or(tree.root, |target| target.touched()),
        x: position.x as f32,
        y: position.y as f32,
        local_x: local.x as f32,
        local_y: local.y as f32,
        button: -1,
        buttons: 0,
        modifiers: Modifiers::default(),
    }
}

/// Of the mouse, at a position in the window.
pub fn touch(phase: TouchPhase, target: Target, position: Point) -> Touch {
    let local = target.from_window * position;
    Touch {
        phase,
        finger: 0,
        target: target.touched(),
        x: position.x as f32,
        y: position.y as f32,
        local_x: local.x as f32,
        local_y: local.y as f32,
    }
}

/// The number of the main button.
pub const MAIN: i32 = 0;

/// The web's number for a button, and its bit among those that are held.
fn number(button: MouseButton) -> Option<(i32, i32)> {
    match button {
        MouseButton::Left => Some((MAIN, 1)),
        MouseButton::Middle => Some((1, 4)),
        MouseButton::Right => Some((2, 2)),
        MouseButton::Back => Some((3, 8)),
        MouseButton::Forward => Some((4, 16)),
        _ => None,
    }
}

fn resize_cursor(edge: ResizeDirection) -> Cursor {
    match edge {
        ResizeDirection::East => Cursor::EResize,
        ResizeDirection::North => Cursor::NResize,
        ResizeDirection::NorthEast => Cursor::NEResize,
        ResizeDirection::NorthWest => Cursor::NWResize,
        ResizeDirection::South => Cursor::SResize,
        ResizeDirection::SouthEast => Cursor::SEResize,
        ResizeDirection::SouthWest => Cursor::SWResize,
        ResizeDirection::West => Cursor::WResize,
    }
}

/// None hides it.
fn icon(cursor: Cursor) -> Option<CursorIcon> {
    Some(match cursor {
        Cursor::None => return None,
        Cursor::Alias => CursorIcon::Alias,
        Cursor::AllScroll => CursorIcon::AllScroll,
        Cursor::Cell => CursorIcon::Cell,
        Cursor::ColResize => CursorIcon::ColResize,
        Cursor::ContextMenu => CursorIcon::ContextMenu,
        Cursor::Copy => CursorIcon::Copy,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::EResize => CursorIcon::EResize,
        Cursor::EWResize => CursorIcon::EwResize,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Help => CursorIcon::Help,
        Cursor::Move => CursorIcon::Move,
        Cursor::NEResize => CursorIcon::NeResize,
        Cursor::NESWResize => CursorIcon::NeswResize,
        Cursor::NResize => CursorIcon::NResize,
        Cursor::NSResize => CursorIcon::NsResize,
        Cursor::NWResize => CursorIcon::NwResize,
        Cursor::NWSEResize => CursorIcon::NwseResize,
        Cursor::NoDrop => CursorIcon::NoDrop,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::RowResize => CursorIcon::RowResize,
        Cursor::SResize => CursorIcon::SResize,
        Cursor::SEResize => CursorIcon::SeResize,
        Cursor::SWResize => CursorIcon::SwResize,
        Cursor::Text => CursorIcon::Text,
        Cursor::WResize => CursorIcon::WResize,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
        // There's no way to say which picture `Url` means.
        _ => CursorIcon::Default,
    })
}
