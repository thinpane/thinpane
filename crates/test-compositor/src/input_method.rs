//! An input method that types what a test says. Smithay has the protocol too, but only for
//! input methods that are programs of their own.

use smithay::reexports::{
    wayland_protocols::wp::text_input::zv3::server::{
        zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
        zwp_text_input_v3::{self, ContentPurpose, ZwpTextInputV3},
    },
    wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New,
        protocol::wl_surface::WlSurface,
    },
};

use crate::compositor::Compositor;

/// What an app tells the input method.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Typing {
    /// Whether something is typed into.
    pub is_enabled: bool,
    pub is_password: bool,
    /// Where the cursor is in the window, and how large.
    pub cursor: [i32; 4],
    /// How often it was turned on.
    pub starts: u32,
}

#[derive(Default)]
pub struct InputMethod {
    app: Option<ZwpTextInputV3>,
    pending: Typing,
    pub typing: Typing,
    /// How often the app has committed its state.
    serial: u32,
}

impl InputMethod {
    pub fn focus(&mut self, window: Option<&WlSurface>, last: Option<&WlSurface>) {
        // Each window has to turn it on again.
        self.pending.is_enabled = false;
        self.typing.is_enabled = false;
        if let Some(app) = &self.app {
            if let Some(last) = last {
                app.leave(last);
            }
            if let Some(window) = window {
                app.enter(window);
            }
        }
    }

    /// Shows a text that isn't finished, with the cursor or what's selected in it.
    pub fn compose(&self, text: &str, cursor: (i32, i32)) {
        let app = self.app();
        app.preedit_string(Some(text.to_owned()), cursor.0, cursor.1);
        app.done(self.serial);
    }

    pub fn commit(&self, text: &str) {
        let app = self.app();
        app.preedit_string(None, 0, 0);
        app.commit_string(Some(text.to_owned()));
        app.done(self.serial);
    }

    fn app(&self) -> &ZwpTextInputV3 {
        self.app.as_ref().expect("the app has no input method")
    }
}

impl GlobalDispatch<ZwpTextInputManagerV3, ()> for Compositor {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        manager: New<ZwpTextInputManagerV3>,
        (): &(),
        data: &mut DataInit<'_, Self>,
    ) {
        data.init(manager, ());
    }
}

impl Dispatch<ZwpTextInputManagerV3, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwpTextInputManagerV3,
        request: zwp_text_input_manager_v3::Request,
        (): &(),
        _: &DisplayHandle,
        data: &mut DataInit<'_, Self>,
    ) {
        if let zwp_text_input_manager_v3::Request::GetTextInput { id, .. } = request {
            state.input_method.app = Some(data.init(id, ()));
        }
    }
}

impl Dispatch<ZwpTextInputV3, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwpTextInputV3,
        request: zwp_text_input_v3::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use zwp_text_input_v3::Request;
        let input_method = &mut state.input_method;
        let pending = &mut input_method.pending;
        match request {
            Request::Enable => {
                pending.is_enabled = true;
                pending.starts += 1;
            }
            Request::Disable => pending.is_enabled = false,
            Request::SetContentType { purpose, .. } => {
                pending.is_password = matches!(purpose.into_result(), Ok(ContentPurpose::Password));
            }
            Request::SetCursorRectangle {
                x,
                y,
                width,
                height,
            } => pending.cursor = [x, y, width, height],
            Request::Commit => {
                input_method.serial += 1;
                input_method.typing = pending.clone();
            }
            _ => {}
        }
    }
}
