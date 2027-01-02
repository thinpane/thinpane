//! Turns keys, pastes and the mouse into what programs expect.

use std::{ffi::c_void, ptr};

use thinpane_native::{Key, Modifiers};

use super::{Terminal, bindings::*, check, encoded, keys::from_code, string};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseEvent {
    pub action: thinpane_native::MouseAction,
    /// The one that the event is about, or that's held.
    pub button: Option<Button>,
    /// From the first cell, in physical pixels.
    pub x: f64,
    pub y: f64,
    pub modifiers: Modifiers,
    /// Whether any button is held.
    pub is_pressed: bool,
}

/// What Ghostty needs to do that.
pub(super) struct Encoders {
    keys: GhosttyKeyEncoder,
    key: GhosttyKeyEvent,
    mouse: GhosttyMouseEncoder,
    mouse_event: GhosttyMouseEvent,
}

impl Encoders {
    pub(super) fn new() -> Self {
        let mut this = Self {
            keys: ptr::null_mut(),
            key: ptr::null_mut(),
            mouse: ptr::null_mut(),
            mouse_event: ptr::null_mut(),
        };
        let same_cell: *const bool = &true;
        // SAFETY: the pointers are valid, and that's the type of the option.
        unsafe {
            check(ghostty_key_encoder_new(ptr::null(), &mut this.keys));
            check(ghostty_key_event_new(ptr::null(), &mut this.key));
            check(ghostty_mouse_encoder_new(ptr::null(), &mut this.mouse));
            check(ghostty_mouse_event_new(ptr::null(), &mut this.mouse_event));
            check(ghostty_mouse_encoder_set(
                this.mouse,
                GHOSTTY_MOUSE_ENCODER_OPT_TRACK_LAST_CELL,
                same_cell.cast(),
            ));
        }
        this
    }
}

impl Drop for Encoders {
    fn drop(&mut self) {
        // SAFETY: nothing else has them.
        unsafe {
            ghostty_key_event_free(self.key);
            ghostty_key_encoder_free(self.keys);
            ghostty_mouse_event_free(self.mouse_event);
            ghostty_mouse_encoder_free(self.mouse);
        }
    }
}

fn to_mods(modifiers: Modifiers) -> GhosttyMods {
    let mut mods = 0;
    for (is_held, bit) in [
        (modifiers.shift, GHOSTTY_MODS_SHIFT),
        (modifiers.ctrl, GHOSTTY_MODS_CTRL),
        (modifiers.alt, GHOSTTY_MODS_ALT),
        (modifiers.meta, GHOSTTY_MODS_SUPER),
    ] {
        if is_held {
            mods |= bit as GhosttyMods;
        }
    }
    mods
}

/// Gives the text that's pasted.
unsafe extern "C" fn read_paste(
    userdata: *mut c_void,
    _: GhosttyString,
    writer: GhosttyWriter,
) -> bool {
    // SAFETY: that's what `paste` passes, which waits for this.
    let text = unsafe { *userdata.cast::<&str>() };
    writer.write.is_some_and(|write| {
        // SAFETY: it's called as Ghostty says.
        unsafe { write(writer.userdata, text.as_ptr(), text.len()) }
    })
}

impl Terminal {
    /// What a key sends, if anything.
    pub fn encode_key(&mut self, key: &Key, is_pressed: bool) -> Vec<u8> {
        let Encoders {
            keys, key: event, ..
        } = self.encoders;
        let action = match (is_pressed, key.is_repeated) {
            (false, _) => GHOSTTY_KEY_ACTION_RELEASE,
            (true, true) => GHOSTTY_KEY_ACTION_REPEAT,
            (true, false) => GHOSTTY_KEY_ACTION_PRESS,
        };
        // Enter, Escape and others aren't text here.
        let text = key.text.as_deref().unwrap_or_default();
        let text = if text.chars().any(char::is_control) {
            ""
        } else {
            text
        };
        // Shift already made it another letter.
        let mut plain = [0; 4];
        let plain = key
            .unmodified
            .map(|letter| &*letter.encode_utf8(&mut plain));
        let is_shifted = key.modifiers.shift && !text.is_empty() && plain != Some(text);
        let consumed = Modifiers {
            shift: is_shifted,
            ..Modifiers::default()
        };
        // SAFETY: the event only has the text until this returns.
        unsafe {
            check(ghostty_key_event_set_action(event, action));
            check(ghostty_key_event_set_key(event, from_code(&key.code)));
            check(ghostty_key_event_set_mods(event, to_mods(key.modifiers)));
            check(ghostty_key_event_set_consumed_mods(
                event,
                to_mods(consumed),
            ));
            check(ghostty_key_event_set_composing(event, key.key == "Dead"));
            check(ghostty_key_event_set_utf8(event, string(text.as_bytes())));
            check(ghostty_key_event_set_unshifted_codepoint(
                event,
                key.unmodified.map_or(0, u32::from),
            ));
            check(ghostty_key_encoder_set_from_terminal(keys, self.raw));
            let data = encoded(|buffer, length, written| {
                ghostty_key_encoder_encode(keys, event, buffer, length, written)
            });
            check(ghostty_key_event_set_utf8(event, string(b"")));
            data
        }
    }

    /// Whether the program wants the mouse. Shift is for selecting anyway, unless the program wants
    /// that too.
    pub fn wants_mouse(&self, modifiers: Modifiers) -> bool {
        self.get(GHOSTTY_TERMINAL_DATA_MOUSE_TRACKING, false) == Some(true)
            && (!modifiers.shift
                || self.get(GHOSTTY_TERMINAL_DATA_MOUSE_SHIFT_CAPTURE, false) == Some(true))
    }

    /// What the program wants the mouse to look like.
    pub fn mouse_shape(&self) -> thinpane_native::MouseCursor {
        use thinpane_native::MouseCursor;

        match self.get(
            GHOSTTY_TERMINAL_DATA_MOUSE_SHAPE,
            GHOSTTY_MOUSE_SHAPE_DEFAULT,
        ) {
            Some(GHOSTTY_MOUSE_SHAPE_TEXT) => MouseCursor::Text,
            Some(GHOSTTY_MOUSE_SHAPE_POINTER) => MouseCursor::Pointer,
            _ => MouseCursor::Default,
        }
    }

    /// What the mouse sends, if anything.
    pub fn encode_mouse(&mut self, mouse: &MouseEvent) -> Vec<u8> {
        use thinpane_native::MouseAction;

        let Encoders {
            mouse: encoder,
            mouse_event: event,
            ..
        } = self.encoders;
        let action = match mouse.action {
            MouseAction::Press => GHOSTTY_MOUSE_ACTION_PRESS,
            MouseAction::Release => GHOSTTY_MOUSE_ACTION_RELEASE,
            MouseAction::Move | MouseAction::Leave => GHOSTTY_MOUSE_ACTION_MOTION,
        };
        let button = mouse.button.map(|button| match button {
            Button::Left => GHOSTTY_MOUSE_BUTTON_LEFT,
            Button::Middle => GHOSTTY_MOUSE_BUTTON_MIDDLE,
            Button::Right => GHOSTTY_MOUSE_BUTTON_RIGHT,
            Button::WheelUp => GHOSTTY_MOUSE_BUTTON_FOUR,
            Button::WheelDown => GHOSTTY_MOUSE_BUTTON_FIVE,
            Button::WheelLeft => GHOSTTY_MOUSE_BUTTON_SIX,
            Button::WheelRight => GHOSTTY_MOUSE_BUTTON_SEVEN,
        });
        let size = self.size();
        let (width, height) = (
            u32::from(size.columns) * size.cell_width,
            u32::from(size.rows) * size.cell_height,
        );
        let size = GhosttyMouseEncoderSize {
            size: size_of::<GhosttyMouseEncoderSize>(),
            screen_width: width,
            screen_height: height,
            cell_width: size.cell_width.max(1),
            cell_height: size.cell_height.max(1),
            padding_top: 0,
            padding_bottom: 0,
            padding_right: 0,
            padding_left: 0,
        };
        let position = GhosttyMousePosition {
            x: mouse.x.clamp(0.0, f64::from(width.saturating_sub(1))) as f32,
            y: mouse.y.clamp(0.0, f64::from(height.saturating_sub(1))) as f32,
        };
        let size: *const GhosttyMouseEncoderSize = &size;
        let is_pressed: *const bool = &mouse.is_pressed;
        // SAFETY: these are the types of the options.
        unsafe {
            check(ghostty_mouse_event_set_action(event, action));
            check(match button {
                Some(button) => ghostty_mouse_event_set_button(event, button),
                None => ghostty_mouse_event_clear_button(event),
            });
            check(ghostty_mouse_event_set_mods(
                event,
                to_mods(mouse.modifiers),
            ));
            check(ghostty_mouse_event_set_position(event, position));
            check(ghostty_mouse_encoder_set_from_terminal(encoder, self.raw));
            check(ghostty_mouse_encoder_set(
                encoder,
                GHOSTTY_MOUSE_ENCODER_OPT_SIZE,
                size.cast(),
            ));
            check(ghostty_mouse_encoder_set(
                encoder,
                GHOSTTY_MOUSE_ENCODER_OPT_ANY_BUTTON_PRESSED,
                is_pressed.cast(),
            ));
            encoded(|buffer, length, written| {
                ghostty_mouse_encoder_encode(encoder, event, buffer, length, written)
            })
        }
    }

    /// Pastes text, which then is in the effects. What could end the paste is replaced.
    pub fn paste(&mut self, text: &str) {
        let kind = string(b"text/plain");
        // Otherwise that's Enter twice.
        let text = text.replace("\r\n", "\n");
        let mut text = &*text;
        let text: *mut &str = &mut text;
        let paste = GhosttyPaste {
            size: size_of::<GhosttyPaste>(),
            location: GHOSTTY_CLIPBOARD_LOCATION_STANDARD,
            source: GHOSTTY_PASTE_SOURCE_TEXT,
            mimes: &kind,
            mimes_len: 1,
            reader: GhosttyMimeReader {
                read: Some(read_paste),
                userdata: text.cast(),
            },
            // The user wants it. Lines are still sent as if they were typed if the program doesn't
            // know of pastes, like in other terminals.
            allow_unsafe: true,
        };
        let mut is_pasted = false;
        self.state.borrow_mut().is_pasting = true;
        // SAFETY: all that's in it is there until this returns.
        let result = unsafe { ghostty_terminal_paste(self.raw, &paste, &mut is_pasted) };
        self.state.borrow_mut().is_pasting = false;
        check(result);
    }
}
