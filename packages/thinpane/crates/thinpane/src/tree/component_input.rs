//! What views of components do with the keyboard, the mouse and scrolling, if they have an
//! [`Input`].

use std::ops::Range;

use kurbo::{Affine, Point, Vec2};
use thinpane_native::{Input, Key, KeyUse, Modifiers, Mouse, MouseAction, MouseButton, Wheel};
use thinpane_runtime::Cursor;

use super::{View, ViewTree};
use crate::{input_method::Field, menu::Offer};

/// Which of them the mouse is on.
#[derive(Default)]
pub(super) struct InputMouse {
    /// Where a button was pressed first, until all are let go. The mouse is only for that one.
    held: Option<(i32, Vec<MouseButton>)>,
    hovered: Option<i32>,
}

impl View {
    pub(super) fn app_input(&self) -> Option<&dyn Input> {
        self.custom.as_ref()?.component.input()
    }
}

impl ViewTree {
    pub(super) fn input(&self, tag: i32) -> Option<&dyn Input> {
        self.views.get(&tag)?.app_input()
    }

    /// The component's view that has the focus.
    pub fn focused_input(&self) -> Option<i32> {
        self.focused().filter(|tag| self.input(*tag).is_some())
    }

    /// That, or the `TextInput`.
    pub fn focused_text(&self) -> Option<i32> {
        self.focused_field().or_else(|| self.focused_input())
    }

    fn in_use(&self) -> Option<(i32, &dyn Input)> {
        let tag = self.focused()?;
        Some((tag, self.input(tag)?))
    }

    /// Has to be called when the window gets or loses the keyboard.
    pub fn set_active(&mut self, is_active: bool) {
        self.is_active = is_active;
        if let Some((_, input)) = self.in_use() {
            input.set_focused(is_active);
        }
    }

    /// Returns what the focused view does with it.
    pub fn press_input_key(&self, key: &Key) -> KeyUse {
        self.in_use()
            .map_or(KeyUse::None, |(_, input)| input.press_key(key))
    }

    pub fn release_input_key(&self, key: &Key) {
        if let Some((_, input)) = self.in_use() {
            input.release_key(key);
        }
    }

    pub(super) fn compose_in_input(&self, text: &str, cursor: Option<Range<usize>>) {
        if let Some((_, input)) = self.in_use() {
            input.compose(text, cursor);
        }
    }

    pub(super) fn commit_in_input(&self, text: &str) {
        if let Some((_, input)) = self.in_use() {
            input.compose("", None);
            input.commit(text);
        }
    }

    pub(super) fn typing_input(&self) -> Option<Field> {
        let (tag, input) = self.in_use()?;
        input.cursor()?;
        Some(Field {
            tag,
            is_secret: false,
        })
    }

    pub(super) fn input_cursor_area(&self) -> Option<kurbo::Rect> {
        let (tag, input) = self.in_use()?;
        let cursor = input.cursor()?;
        Some(self.to_window(tag).transform_rect_bbox(cursor.area))
    }

    /// For [`ViewTree::cursor`], if it blinks.
    pub(super) fn input_cursor(&self) -> Option<(i32, i32, usize)> {
        let (tag, input) = self.in_use()?;
        let cursor = input.cursor().filter(|cursor| cursor.blinks)?;
        Some((tag, 0, cursor.version as usize))
    }

    /// Says whether the text cursor is seen now.
    pub fn show_cursor(&mut self, is_shown: bool) {
        if self.shows_cursor == is_shown {
            return;
        }
        self.shows_cursor = is_shown;
        if let Some((tag, input)) = self.in_use()
            && input.cursor().is_some_and(|cursor| cursor.blinks)
        {
            self.forget_drawing(tag);
        }
    }

    pub(super) fn text_selected_in_input(&self) -> Option<String> {
        let (_, input) = self.in_use()?;
        input.selected_text().filter(|text| !text.is_empty())
    }

    pub fn select_all_in_input(&self) -> bool {
        let input = self.in_use();
        input.inspect(|(_, input)| input.select_all()).is_some()
    }

    pub(super) fn paste_into_input(&self, tag: i32, text: &str) {
        if let Some(input) = self.input(tag) {
            input.paste(text);
        }
    }

    pub(super) fn input_menu(&self) -> Option<(i32, Offer)> {
        let (tag, input) = self.in_use()?;
        let offer = Offer {
            cuts: false,
            pastes: true,
            copies: input.selected_text().is_some_and(|text| !text.is_empty()),
            selects: true,
        };
        Some((tag, offer))
    }

    /// Presses a mouse button on a component's view, which gets the focus. Returns whether there's
    /// one that has a use for it.
    pub fn press_input(
        &mut self,
        position: Point,
        button: MouseButton,
        clicks: u32,
        modifiers: Modifiers,
    ) -> bool {
        let tag = if let Some((tag, buttons)) = &mut self.input_mouse.held {
            if !buttons.contains(&button) {
                buttons.push(button);
            }
            *tag
        } else {
            let target = self.hit_test(position);
            let Some(tag) = target
                .map(|target| target.tag)
                .filter(|tag| self.input(*tag).is_some())
            else {
                return false;
            };
            self.focus_pressed(Some(tag));
            self.input_mouse.held = Some((tag, vec![button]));
            tag
        };
        let action = MouseAction::Press;
        self.use_mouse(tag, action, Some(button), position, clicks, modifiers)
    }

    /// Returns whether the button was held on a component's view.
    pub fn release_input(
        &mut self,
        position: Point,
        button: MouseButton,
        modifiers: Modifiers,
    ) -> bool {
        let Some((tag, buttons)) = &mut self.input_mouse.held else {
            return false;
        };
        let tag = *tag;
        let Some(index) = buttons.iter().position(|held| *held == button) else {
            return false;
        };
        buttons.remove(index);
        if buttons.is_empty() {
            self.input_mouse.held = None;
        }
        let action = MouseAction::Release;
        self.use_mouse(tag, action, Some(button), position, 1, modifiers);
        true
    }

    /// Lets go of all buttons.
    pub fn cancel_input_mouse(&mut self, position: Point, modifiers: Modifiers) {
        while let Some((_, buttons)) = &self.input_mouse.held
            && let Some(button) = buttons.first().copied()
        {
            self.release_input(position, button, modifiers);
        }
    }

    /// Has to be called when the mouse moved or left the window, before what's under it is looked
    /// up. Returns whether a component's view holds it.
    pub fn move_over_input(&mut self, position: Option<Point>, modifiers: Modifiers) -> bool {
        if let Some((tag, buttons)) = &self.input_mouse.held {
            if let Some(position) = position {
                let button = buttons.first().copied();
                self.use_mouse(*tag, MouseAction::Move, button, position, 1, modifiers);
            }
            return true;
        }
        let over = position.and_then(|position| {
            let tag = self.hit_test(position)?.tag;
            self.input(tag).map(|_| (tag, position))
        });
        let hovered = over.map(|(tag, _)| tag);
        let last = std::mem::replace(&mut self.input_mouse.hovered, hovered);
        if let Some(last) = last.filter(|last| Some(*last) != hovered) {
            let position = position.unwrap_or_default();
            self.use_mouse(last, MouseAction::Leave, None, position, 1, modifiers);
        }
        if let Some((tag, position)) = over {
            self.use_mouse(tag, MouseAction::Move, None, position, 1, modifiers);
        }
        false
    }

    /// Uses the wheel at a point in the window. `delta` is how far it scrolls. Returns whether a
    /// component's view there has another use for it.
    pub fn turn_input_wheel(&self, position: Point, delta: Vec2, modifiers: Modifiers) -> bool {
        let Some(target) = self.hit_test(position) else {
            return false;
        };
        let Some(input) = self.input(target.tag) else {
            return false;
        };
        input.wheel(&Wheel {
            delta: super::scrolling::delta_in(super::linear(target.from_window), delta),
            position: target.from_window * position,
            modifiers,
        })
    }

    fn use_mouse(
        &self,
        tag: i32,
        action: MouseAction,
        button: Option<MouseButton>,
        position: Point,
        clicks: u32,
        modifiers: Modifiers,
    ) -> bool {
        // It may be gone.
        let Some(input) = self.input(tag) else {
            return false;
        };
        let to_window = self.to_window(tag);
        let from_window = if to_window.determinant() == 0.0 {
            Affine::IDENTITY
        } else {
            to_window.inverse()
        };
        input.mouse(&Mouse {
            action,
            button,
            position: from_window * position,
            clicks,
            modifiers,
        })
    }
}

pub(super) fn to_cursor(cursor: thinpane_native::MouseCursor) -> Cursor {
    match cursor {
        thinpane_native::MouseCursor::Default => Cursor::Default,
        thinpane_native::MouseCursor::Text => Cursor::Text,
        thinpane_native::MouseCursor::Pointer => Cursor::Pointer,
    }
}
