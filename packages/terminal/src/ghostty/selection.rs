//! Selects text with the mouse, as Ghostty does.

use std::{ffi::c_void, ptr};

use super::{Terminal, bindings::*, check};

/// Where the mouse is while it selects, from the first cell in physical pixels. It can be
/// outside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    pub x: f64,
    pub y: f64,
    /// Selects a rectangle.
    pub is_block: bool,
}

pub(super) struct Gesture {
    raw: GhosttySelectionGesture,
    press: GhosttySelectionGestureEvent,
    drag: GhosttySelectionGestureEvent,
    tick: GhosttySelectionGestureEvent,
    release: GhosttySelectionGestureEvent,
}

impl Gesture {
    pub(super) fn new() -> Self {
        let mut raw = ptr::null_mut();
        // SAFETY: the pointer is valid.
        check(unsafe { ghostty_selection_gesture_new(ptr::null(), &mut raw) });
        let event = |kind| {
            let mut event = ptr::null_mut();
            // SAFETY: the pointer is valid.
            check(unsafe { ghostty_selection_gesture_event_new(ptr::null(), &mut event, kind) });
            event
        };
        Self {
            raw,
            press: event(GHOSTTY_SELECTION_GESTURE_EVENT_TYPE_PRESS),
            drag: event(GHOSTTY_SELECTION_GESTURE_EVENT_TYPE_DRAG),
            tick: event(GHOSTTY_SELECTION_GESTURE_EVENT_TYPE_AUTOSCROLL_TICK),
            release: event(GHOSTTY_SELECTION_GESTURE_EVENT_TYPE_RELEASE),
        }
    }

    pub(super) fn free(&mut self, terminal: GhosttyTerminal) {
        // SAFETY: nothing else has them, and the terminal is still there.
        unsafe {
            for event in [self.press, self.drag, self.tick, self.release] {
                ghostty_selection_gesture_event_free(event);
            }
            ghostty_selection_gesture_free(self.raw, terminal);
        }
    }
}

/// The type of the value has to be the option's.
fn set<T>(
    event: GhosttySelectionGestureEvent,
    option: GhosttySelectionGestureEventOption,
    value: &T,
) {
    let value: *const T = value;
    // SAFETY: Ghostty copies it.
    check(unsafe { ghostty_selection_gesture_event_set(event, option, value.cast()) });
}

/// For Ghostty to write to.
fn nothing() -> GhosttySelection {
    let none = GhosttyGridRef {
        node: ptr::null_mut(),
        x: 0,
        y: 0,
    };
    GhosttySelection {
        start: none,
        end: none,
        rectangle: false,
    }
}

impl Terminal {
    fn geometry(&self) -> GhosttySelectionGestureGeometry {
        let size = self.size();
        GhosttySelectionGestureGeometry {
            columns: size.columns.into(),
            cell_width: size.cell_width.max(1),
            padding_left: 0,
            screen_height: u32::from(size.rows) * size.cell_height.max(1),
        }
    }

    /// The closest cell to a place on the screen.
    pub fn cell_at(&self, x: f64, y: f64) -> (u16, u16) {
        let size = self.size();
        let cell = |position: f64, length: u32, count: u16| {
            let index = (position / f64::from(length.max(1))).floor();
            index.clamp(0.0, f64::from(count.saturating_sub(1))) as u16
        };
        (
            cell(x, size.cell_width, size.columns),
            cell(y, size.cell_height, size.rows),
        )
    }

    /// It's only good until something changes.
    pub(super) fn grid_ref(
        &self,
        tag: GhosttyPointTag,
        column: u16,
        row: u32,
    ) -> Option<GhosttyGridRef> {
        let point = GhosttyPoint {
            tag,
            value: GhosttyPointValue {
                coordinate: GhosttyPointCoordinate { x: column, y: row },
            },
        };
        let mut found = GhosttyGridRef {
            node: ptr::null_mut(),
            x: 0,
            y: 0,
        };
        // SAFETY: the pointer is valid.
        let result = unsafe { ghostty_terminal_grid_ref(self.raw, point, &mut found) };
        (result == GHOSTTY_SUCCESS).then_some(found)
    }

    /// Starts to select. `clicks` is how many times in a row the mouse was pressed: that selects by
    /// letter, word and line.
    pub fn start_selection(&mut self, x: f64, y: f64, clicks: u32) {
        let (column, row) = self.cell_at(x, y);
        let Some(cell) = self.grid_ref(GHOSTTY_POINT_TAG_VIEWPORT, column, row.into()) else {
            return;
        };
        let behavior = match clicks {
            0 | 1 => GHOSTTY_SELECTION_GESTURE_BEHAVIOR_CELL,
            2 => GHOSTTY_SELECTION_GESTURE_BEHAVIOR_WORD,
            _ => GHOSTTY_SELECTION_GESTURE_BEHAVIOR_LINE,
        };
        let press = self.gesture.press;
        set(press, GHOSTTY_SELECTION_GESTURE_EVENT_OPT_REF, &cell);
        set(
            press,
            GHOSTTY_SELECTION_GESTURE_EVENT_OPT_POSITION,
            &GhosttySurfacePosition { x, y },
        );
        // Thinpane counts the clicks, so each is the first one here.
        set(
            press,
            GHOSTTY_SELECTION_GESTURE_EVENT_OPT_BEHAVIORS,
            &GhosttySelectionGestureBehaviors {
                single_click: behavior,
                double_click: behavior,
                triple_click: behavior,
            },
        );
        // SAFETY: both are there.
        unsafe { ghostty_selection_gesture_reset(self.gesture.raw, self.raw) };
        let selection = self.apply(press);
        self.select(selection.as_ref());
    }

    /// Selects up to where the mouse is now. Returns whether it's past the top or the bottom, so
    /// that [`Self::scroll_selection`] has to be called from time to time.
    pub fn drag_selection(&mut self, drag: &Drag) -> bool {
        let (column, row) = self.cell_at(drag.x, drag.y);
        let Some(cell) = self.grid_ref(GHOSTTY_POINT_TAG_VIEWPORT, column, row.into()) else {
            return false;
        };
        let event = self.gesture.drag;
        set(event, GHOSTTY_SELECTION_GESTURE_EVENT_OPT_REF, &cell);
        self.move_selection(event, drag);
        self.scrolls_selection()
    }

    /// Scrolls by a row if the mouse is past the top or the bottom, and selects that too. Returns
    /// whether it still is.
    pub fn scroll_selection(&mut self, drag: &Drag) -> bool {
        if !self.scrolls_selection() {
            return false;
        }
        let (column, row) = self.cell_at(drag.x, drag.y);
        let event = self.gesture.tick;
        set(
            event,
            GHOSTTY_SELECTION_GESTURE_EVENT_OPT_VIEWPORT,
            &GhosttyPointCoordinate {
                x: column,
                y: row.into(),
            },
        );
        self.move_selection(event, drag);
        self.scrolls_selection()
    }

    fn move_selection(&mut self, event: GhosttySelectionGestureEvent, drag: &Drag) {
        let Drag { x, y, is_block } = *drag;
        set(
            event,
            GHOSTTY_SELECTION_GESTURE_EVENT_OPT_POSITION,
            &GhosttySurfacePosition { x, y },
        );
        set(
            event,
            GHOSTTY_SELECTION_GESTURE_EVENT_OPT_GEOMETRY,
            &self.geometry(),
        );
        set(
            event,
            GHOSTTY_SELECTION_GESTURE_EVENT_OPT_RECTANGLE,
            &is_block,
        );
        if let Some(selection) = self.apply(event) {
            self.select(Some(&selection));
        }
    }

    fn scrolls_selection(&self) -> bool {
        let mut direction = GHOSTTY_SELECTION_GESTURE_AUTOSCROLL_NONE;
        let out: *mut GhosttySelectionGestureAutoscroll = &mut direction;
        // SAFETY: that's its type.
        let result = unsafe {
            ghostty_selection_gesture_get(
                self.gesture.raw,
                self.raw,
                GHOSTTY_SELECTION_GESTURE_DATA_AUTOSCROLL,
                out.cast::<c_void>(),
            )
        };
        result == GHOSTTY_SUCCESS && direction != GHOSTTY_SELECTION_GESTURE_AUTOSCROLL_NONE
    }

    pub fn end_selection(&mut self) {
        self.apply(self.gesture.release);
    }

    fn apply(&mut self, event: GhosttySelectionGestureEvent) -> Option<GhosttySelection> {
        let mut selection = nothing();
        // SAFETY: nothing changed since the event was made.
        let result = unsafe {
            ghostty_selection_gesture_event(self.gesture.raw, self.raw, event, &mut selection)
        };
        (result == GHOSTTY_SUCCESS).then_some(selection)
    }

    /// Selects something, or nothing.
    fn select(&mut self, selection: Option<&GhosttySelection>) {
        let selection = selection.map_or(ptr::null(), ptr::from_ref);
        // SAFETY: it was made just now.
        check(unsafe {
            ghostty_terminal_set(self.raw, GHOSTTY_TERMINAL_OPT_SELECTION, selection.cast())
        });
    }

    pub fn clear_selection(&mut self) {
        self.select(None);
    }

    pub fn select_all(&mut self) {
        let mut selection = nothing();
        // SAFETY: the pointer is valid.
        if unsafe { ghostty_terminal_select_all(self.raw, &mut selection) } == GHOSTTY_SUCCESS {
            self.select(Some(&selection));
        }
    }

    fn selection(&self) -> Option<GhosttySelection> {
        self.get(GHOSTTY_TERMINAL_DATA_SELECTION, nothing())
    }

    pub fn has_selection(&self) -> bool {
        self.selection().is_some()
    }

    /// Empty if nothing is selected.
    pub fn selected_text(&self) -> String {
        self.selection()
            .map(|selection| self.text_of(Some(&selection)))
            .unwrap_or_default()
    }

    /// The history and the screen.
    #[cfg(test)]
    pub fn text(&self) -> String {
        self.text_of(None)
    }
}
