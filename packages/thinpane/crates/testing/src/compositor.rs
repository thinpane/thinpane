//! The Wayland side: what the app talks to.

use std::{
    collections::BTreeMap,
    fs::File,
    io::Write,
    mem,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    sync::Arc,
    thread,
    time::Instant,
};

use smithay::{
    backend::{
        allocator::{Fourcc, dmabuf::Dmabuf},
        egl::{EGLContext, EGLDevice, EGLDisplay},
        input::{Axis, AxisSource, ButtonState, KeyState},
        renderer::{ExportMem, ImportDma, Renderer, Texture, gles::GlesRenderer},
    },
    delegate_compositor, delegate_cursor_shape, delegate_data_device, delegate_dmabuf,
    delegate_fractional_scale, delegate_output, delegate_primary_selection, delegate_seat,
    delegate_shm, delegate_viewporter, delegate_xdg_activation, delegate_xdg_decoration,
    delegate_xdg_foreign, delegate_xdg_shell,
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{FilterResult, KeyboardHandle, Keycode, XkbConfig},
        pointer::{
            AxisFrame, ButtonEvent, CursorImageStatus, GrabStartData, MotionEvent, PointerHandle,
        },
        touch::{self, TouchHandle},
    },
    output::{Mode as ScreenMode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        wayland_protocols::{
            wp::text_input::zv3::server::zwp_text_input_manager_v3::ZwpTextInputManagerV3,
            xdg::{
                decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode,
                shell::server::xdg_toplevel::{self, ResizeEdge},
            },
        },
        wayland_server::{
            self, DisplayHandle, Resource,
            backend::ClientData,
            protocol::{
                wl_buffer::WlBuffer, wl_callback::WlCallback, wl_data_device_manager::DndAction,
                wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface,
            },
        },
    },
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Serial, Size, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            BufferAssignment, CompositorClientState, CompositorHandler, CompositorState,
            SurfaceAttributes, with_states,
        },
        cursor_shape::CursorShapeManagerState,
        dmabuf::{
            DmabufFeedbackBuilder, DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier,
            get_dmabuf,
        },
        fractional_scale::{
            FractionalScaleHandler, FractionalScaleManagerState, with_fractional_scale,
        },
        output::OutputHandler,
        selection::{
            SelectionHandler, SelectionSource, SelectionTarget,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
                SourceMetadata, request_data_device_client_selection, set_data_device_focus,
                set_data_device_selection, start_dnd,
            },
            primary_selection::{
                PrimarySelectionHandler, PrimarySelectionState, request_primary_client_selection,
                set_primary_focus, set_primary_selection,
            },
        },
        shell::xdg::{
            PopupSurface, PositionerState, SurfaceCachedState, ToplevelSurface, XdgShellHandler,
            XdgShellState, XdgToplevelSurfaceData,
            decoration::{XdgDecorationHandler, XdgDecorationState},
        },
        shm::{ShmHandler, ShmState},
        tablet_manager::TabletSeatHandler,
        viewporter::ViewporterState,
        xdg_activation::{
            XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData,
        },
        xdg_foreign::{XdgForeignHandler, XdgForeignState},
    },
};

use crate::{Key, Picture, REPEAT_DELAY, input_method::InputMethod};

/// The code Linux gives the main mouse button, `BTN_LEFT`.
pub const MAIN_BUTTON: u32 = 0x110;
pub const RIGHT_BUTTON: u32 = 0x111;
pub const MIDDLE_BUTTON: u32 = 0x112;

/// The screen windows open on, whose size it has when it's maximized or full screen.
const SCREEN: (i32, i32) = (400, 300);
const OTHER_SCREEN: (i32, i32) = (500, 200);

/// The kind of text that apps copy.
pub const TEXT: &str = "text/plain;charset=utf-8";

/// What another app copied, by its MIME types.
type Offered = Arc<BTreeMap<String, Vec<u8>>>;

pub struct Compositor {
    compositor: CompositorState,
    xdg_shell: XdgShellState,
    activation: XdgActivationState,
    foreign: XdgForeignState,
    shm: ShmState,
    dmabuf: DmabufState,
    seats: SeatState<Self>,
    mouse: PointerHandle<Self>,
    touchscreen: TouchHandle<Self>,
    keyboard: KeyboardHandle<Self>,
    renderer: GlesRenderer,
    /// The first window's, unless the app chooses it.
    size: Option<Size<i32, Logical>>,
    /// The one with the windows is the first.
    screens: [Output; 2],
    /// How many pixels a screen has for each of those.
    scale: f64,
    started: Instant,
    /// By how many opened before.
    windows: BTreeMap<u32, Window>,
    pub opened_windows: u32,
    /// The one that everything is about.
    pub current: u32,
    /// The name of the mouse cursor, unless it's hidden.
    pub cursor: Option<&'static str>,
    /// Whether frames are copied to `picture`.
    pub copies_frames: bool,
    /// Whether the app only draws the next frame when it's told to.
    pub is_paced: bool,
    callbacks: Vec<WlCallback>,
    display: DisplayHandle,
    seat: Seat<Self>,
    data_device: DataDeviceState,
    primary_selection: PrimarySelectionState,
    /// What the app copied or selected, since it was last asked for.
    pub offers: Vec<SelectionTarget>,
    /// What another app drags.
    dragged: Offered,
    /// Whether the app takes that where the mouse is.
    pub takes_drag: bool,
    /// How many times it has read all that was dropped.
    pub finished_drops: usize,
    pub input_method: InputMethod,
    /// Where the app waits for texts that never come.
    unanswered: Vec<OwnedFd>,
}

pub struct Window {
    toplevel: ToplevelSurface,
    /// Unless the app chooses it.
    size: Option<Size<i32, Logical>>,
    /// The same when it's neither maximized nor full screen.
    usual_size: Option<Size<i32, Logical>>,
    pub is_minimized: bool,
    /// Whether it asked for the user's attention.
    pub wants_attention: bool,
    /// Whether it asked for a title bar that it doesn't draw itself.
    pub wants_title_bar: bool,
    /// How many times it asked to move with the mouse.
    pub moves: u32,
    /// The edges that it asked to resize with the mouse, since they were last looked at.
    pub resized: Vec<ResizeEdge>,
    /// Where it asked for the desktop's menu last.
    pub menu: Option<(i32, i32)>,
    /// What it shows.
    pub picture: Option<Picture>,
    /// The same with the shadow around it.
    pub surroundings: Option<Picture>,
    /// How many frames it has shown.
    pub frames: u64,
    /// When it got the keyboard last.
    focused: Option<Instant>,
    /// Whether it's behind others, where desktops don't ask for any more.
    is_hidden: bool,
    /// Of frames that it drew since then.
    held: Vec<WlCallback>,
}

impl Window {
    fn new(toplevel: ToplevelSurface, size: Option<Size<i32, Logical>>) -> Self {
        Self {
            toplevel,
            size,
            usual_size: size,
            is_minimized: false,
            wants_attention: false,
            wants_title_bar: false,
            moves: 0,
            resized: Vec::new(),
            menu: None,
            picture: None,
            surroundings: None,
            frames: 0,
            focused: None,
            is_hidden: false,
            held: Vec::new(),
        }
    }

    pub fn title(&self) -> Option<String> {
        with_states(self.toplevel.wl_surface(), |states| {
            let window = states.data_map.get::<XdgToplevelSurfaceData>().unwrap();
            window.lock().unwrap().title.clone()
        })
    }
}

impl Compositor {
    pub fn new(
        display: &DisplayHandle,
        size: Option<Size<i32, Logical>>,
        scale: f64,
        draws_title_bars: bool,
    ) -> Self {
        let (renderer, device) = open_gpu();
        // The formats that `read` can copy.
        let formats = renderer
            .dmabuf_formats()
            .into_iter()
            .filter(|format| matches!(format.code, Fourcc::Argb8888 | Fourcc::Xrgb8888));
        let feedback = DmabufFeedbackBuilder::new(device, formats)
            .build()
            .expect("failed to describe the GPU");
        let mut dmabuf = DmabufState::new();
        dmabuf.create_global_with_default_feedback::<Self>(display, &feedback);

        // How apps learn the scale, and say that they drew for it.
        FractionalScaleManagerState::new::<Self>(display);
        let screens = [("first", SCREEN), ("other", OTHER_SCREEN)]
            .map(|(name, size)| add_screen(display, name, size.into(), scale));
        ViewporterState::new::<Self>(display);
        // Apps say which cursor they want, instead of drawing it.
        CursorShapeManagerState::new::<Self>(display);
        display.create_global::<Self, ZwpTextInputManagerV3, _>(1, ());
        // Apps ask for a title bar, or say that they draw it. The tests only see that they do.
        if draws_title_bars {
            XdgDecorationState::new::<Self>(display);
        }
        let mut seats = SeatState::new();
        let mut seat = seats.new_wl_seat(display, "test");
        let mouse = seat.add_pointer();
        let touchscreen = seat.add_touch();
        // Keys that are only pressed aren't held long enough to repeat.
        let keyboard = seat
            .add_keyboard(XkbConfig::default(), REPEAT_DELAY.as_millis() as i32, 20)
            .expect("failed to make a keyboard");
        Self {
            compositor: CompositorState::new::<Self>(display),
            xdg_shell: XdgShellState::new::<Self>(display),
            activation: XdgActivationState::new::<Self>(display),
            foreign: XdgForeignState::new::<Self>(display),
            shm: ShmState::new::<Self>(display, []),
            dmabuf,
            seats,
            mouse,
            touchscreen,
            keyboard,
            renderer,
            size,
            screens,
            scale,
            started: Instant::now(),
            windows: BTreeMap::new(),
            opened_windows: 0,
            current: 0,
            cursor: None,
            copies_frames: true,
            is_paced: false,
            callbacks: Vec::new(),
            display: display.clone(),
            seat,
            data_device: DataDeviceState::new::<Self>(display),
            primary_selection: PrimarySelectionState::new::<Self>(display),
            offers: Vec::new(),
            dragged: Offered::default(),
            takes_drag: false,
            finished_drops: 0,
            input_method: InputMethod::default(),
            unanswered: Vec::new(),
        }
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Outside the window, there may be a part of its shadow that doesn't take the mouse.
    pub fn move_mouse(&mut self, x: i32, y: i32) {
        let window = self.surface().clone();
        let origin = self.origin();
        let position = Point::from((x, y)) - origin;
        let takes_mouse = with_states(&window, |states| {
            let mut attributes = states.cached_state.get::<SurfaceAttributes>();
            let region = attributes.current().input_region.as_ref();
            region.is_none_or(|region| region.contains(position))
        });
        let event = MotionEvent {
            location: middle(x, y),
            serial: SERIAL_COUNTER.next_serial(),
            time: self.time(),
        };
        let mouse = self.mouse.clone();
        let window = takes_mouse.then_some((window, origin.to_f64()));
        mouse.motion(self, window, &event);
        mouse.frame(self);
    }

    /// Takes the mouse out of the window.
    pub fn remove_mouse(&mut self) {
        let event = MotionEvent {
            location: (-1.0, -1.0).into(),
            serial: SERIAL_COUNTER.next_serial(),
            time: self.time(),
        };
        let mouse = self.mouse.clone();
        mouse.motion(self, None, &event);
        mouse.frame(self);
    }

    /// Pressing one gives the window below the mouse the keyboard, like on most desktops.
    pub fn mouse_button(&mut self, button: u32, state: ButtonState) {
        if state == ButtonState::Pressed
            && let Some(window) = self.mouse.current_focus()
        {
            self.use_keyboard_in(window);
        }
        let event = ButtonEvent {
            serial: SERIAL_COUNTER.next_serial(),
            time: self.time(),
            button,
            state,
        };
        let mouse = self.mouse.clone();
        mouse.button(self, &event);
        mouse.frame(self);
    }

    pub fn key(&mut self, key: Key, state: KeyState) {
        // XKB's codes are higher than Linux's.
        let code = Keycode::new(key as u32 + 8);
        let keyboard = self.keyboard.clone();
        let serial = SERIAL_COUNTER.next_serial();
        let time = self.time();
        keyboard.input::<(), _>(self, code, state, serial, time, |_, _, _| {
            FilterResult::Forward
        });
    }

    /// Copies or selects something as another app, as each of these MIME types. Without any, it
    /// says that it's a text, but never which.
    pub fn offer(&mut self, target: SelectionTarget, data: Option<&[(&str, &[u8])]>) {
        let data = data.map(offered);
        let kinds = match &data {
            Some(data) => data.keys().cloned().collect(),
            None => vec![TEXT.to_owned()],
        };
        match target {
            SelectionTarget::Clipboard => {
                set_data_device_selection::<Self>(&self.display, &self.seat, kinds, data);
            }
            SelectionTarget::Primary => {
                set_primary_selection::<Self>(&self.display, &self.seat, kinds, data);
            }
        }
    }

    /// Starts to drag something as another app, as each of these MIME types. The mouse has to be
    /// outside the windows, with its main button held.
    pub fn start_drag(&mut self, data: &[(&str, &[u8])]) {
        self.dragged = offered(data);
        self.takes_drag = false;
        let start = GrabStartData {
            focus: None,
            button: MAIN_BUTTON,
            location: self.mouse.current_location(),
        };
        let metadata = SourceMetadata {
            mime_types: self.dragged.keys().cloned().collect(),
            dnd_action: DndAction::Copy | DndAction::Move,
        };
        let (display, seat) = (self.display.clone(), self.seat.clone());
        let serial = SERIAL_COUNTER.next_serial();
        start_dnd(&display, &seat, self, serial, Some(start), None, metadata);
    }

    /// Asks the app to write what it copied or selected, as this MIME type.
    pub fn request(&mut self, target: SelectionTarget, kind: &str, to: OwnedFd) {
        let kind = kind.to_owned();
        match target {
            SelectionTarget::Clipboard => {
                request_data_device_client_selection::<Self>(&self.seat, kind, to)
                    .expect("the app copied nothing of this type");
            }
            SelectionTarget::Primary => {
                request_primary_client_selection::<Self>(&self.seat, kind, to)
                    .expect("the app selected nothing of this type");
            }
        }
    }

    /// Changes what the keys type.
    pub fn use_keyboard(&mut self, layout: &str, variant: &str) {
        let keyboard = self.keyboard.clone();
        let config = XkbConfig {
            layout,
            variant,
            ..XkbConfig::default()
        };
        keyboard
            .set_xkb_config(self, config)
            .expect("there's no such keyboard");
    }

    /// Gives the window the keyboard, or takes it away.
    pub fn focus_window(&mut self, is_focused: bool) {
        self.give_keyboard(is_focused.then(|| self.surface().clone()));
    }

    /// Lets a window of the app come to the front, for when the user clicks something outside it.
    pub fn activation_token(&mut self) -> String {
        let (token, _) = self.activation.create_external_token(None);
        token.to_string()
    }

    fn use_keyboard_in(&mut self, window: WlSurface) {
        if self.keyboard.current_focus().as_ref() != Some(&window) {
            self.give_keyboard(Some(window));
        }
    }

    /// The one that has the keyboard.
    pub fn focused_window(&self) -> Option<u32> {
        self.number(&self.keyboard.current_focus()?)
    }

    fn give_keyboard(&mut self, window: Option<WlSurface>) {
        let number = window.as_ref().and_then(|window| self.number(window));
        if let Some(number) = number {
            self.windows.get_mut(&number).unwrap().focused = Some(Instant::now());
        }
        let keyboard = self.keyboard.clone();
        // It may be closed.
        let last = keyboard.current_focus().filter(Resource::is_alive);
        self.input_method.focus(window.as_ref(), last.as_ref());
        keyboard.set_focus(self, window, SERIAL_COUNTER.next_serial());
    }

    /// `clicks` are down and to the right.
    pub fn turn_wheel(&mut self, axis: Axis, clicks: i32) {
        let frame = AxisFrame::new(self.time())
            .source(AxisSource::Wheel)
            .v120(axis, clicks * 120)
            // What desktops send for a click.
            .value(axis, f64::from(clicks) * 15.0);
        self.scroll(frame);
    }

    pub fn move_fingers(&mut self, x: f64, y: f64) {
        let frame = AxisFrame::new(self.time())
            .source(AxisSource::Finger)
            .value(Axis::Horizontal, x)
            .value(Axis::Vertical, y);
        self.scroll(frame);
    }

    pub fn lift_fingers(&mut self) {
        let end = AxisFrame::new(self.time())
            .source(AxisSource::Finger)
            .stop(Axis::Horizontal)
            .stop(Axis::Vertical);
        self.scroll(end);
    }

    fn scroll(&mut self, frame: AxisFrame) {
        let mouse = self.mouse.clone();
        mouse.axis(self, frame);
        mouse.frame(self);
    }

    pub fn put_finger(&mut self, finger: u32, x: u32, y: u32) {
        let window = self.surface().clone();
        self.use_keyboard_in(window.clone());
        let event = touch::DownEvent {
            slot: Some(finger).into(),
            location: middle(x as i32, y as i32),
            serial: SERIAL_COUNTER.next_serial(),
            time: self.time(),
        };
        let touchscreen = self.touchscreen.clone();
        let origin = self.origin().to_f64();
        touchscreen.down(self, Some((window, origin)), &event);
        touchscreen.frame(self);
    }

    pub fn move_finger(&mut self, finger: u32, x: u32, y: u32) {
        self.move_finger_partly(finger, x, y);
        self.touchscreen.clone().frame(self);
    }

    fn move_finger_partly(&mut self, finger: u32, x: u32, y: u32) {
        let window = self.surface().clone();
        let event = touch::MotionEvent {
            slot: Some(finger).into(),
            location: middle(x as i32, y as i32),
            time: self.time(),
        };
        let touchscreen = self.touchscreen.clone();
        let origin = self.origin().to_f64();
        touchscreen.motion(self, Some((window, origin)), &event);
    }

    pub fn lift_finger(&mut self, finger: u32) {
        let event = touch::UpEvent {
            slot: Some(finger).into(),
            serial: SERIAL_COUNTER.next_serial(),
            time: self.time(),
        };
        let touchscreen = self.touchscreen.clone();
        touchscreen.up(self, &event);
        touchscreen.frame(self);
    }

    pub fn cancel_finger(&mut self, finger: u32, x: u32, y: u32) {
        // Smithay cancels only those whose movement isn't complete.
        self.move_finger_partly(finger, x, y);
        self.touchscreen.clone().cancel(self);
    }

    pub fn close_window(&self) {
        self.window().toplevel.send_close();
    }

    /// The first that's still open, which is the app's main one.
    pub fn first_window(&self) -> Option<u32> {
        self.windows.keys().next().copied()
    }

    /// How many frames all windows have shown, and how many windows there are.
    pub fn progress(&self) -> (u64, usize) {
        let frames = self.windows.values().map(|window| window.frames).sum();
        (frames, self.windows.len())
    }

    pub fn maximize_window(&mut self, is_maximized: bool) {
        let window = self.window().toplevel.clone();
        self.set_state(&window, xdg_toplevel::State::Maximized, is_maximized);
    }

    fn set_state(&mut self, window: &ToplevelSurface, state: xdg_toplevel::State, is_set: bool) {
        let Some(window) = self.find_toplevel(window) else {
            return;
        };
        window.size = window.toplevel.with_pending_state(|pending| {
            if is_set {
                pending.states.set(state);
            } else {
                pending.states.unset(state);
            }
            let is_large = pending.states.contains(xdg_toplevel::State::Maximized)
                || pending.states.contains(xdg_toplevel::State::Fullscreen);
            pending.size = if is_large {
                Some(SCREEN.into())
            } else {
                window.usual_size
            };
            pending.size
        });
        window.toplevel.send_configure();
    }

    /// Puts the window at the left half of the screen, like GNOME does.
    pub fn tile_window(&mut self) {
        let window = self.window().toplevel.clone();
        let Some(window) = self.find_toplevel(&window) else {
            return;
        };
        let size = Size::from((SCREEN.0 / 2, SCREEN.1));
        window.size = Some(size);
        window.toplevel.with_pending_state(|state| {
            for edge in [
                xdg_toplevel::State::TiledLeft,
                xdg_toplevel::State::TiledTop,
                xdg_toplevel::State::TiledBottom,
            ] {
                state.states.set(edge);
            }
            state.size = Some(size);
        });
        window.toplevel.send_configure();
    }

    /// Where the window's surface is, which is larger if it has a shadow.
    fn origin(&self) -> Point<i32, Logical> {
        geometry(self.surface()).map_or_else(Point::default, |area| Point::default() - area.loc)
    }

    pub fn change_screen(&mut self) {
        for window in self.windows.values() {
            self.screens[0].leave(window.toplevel.wl_surface());
            self.screens[1].enter(window.toplevel.wl_surface());
        }
        self.screens.swap(0, 1);
    }

    pub fn min_size(&self) -> Size<i32, Logical> {
        with_states(self.surface(), |states| {
            let mut state = states.cached_state.get::<SurfaceCachedState>();
            state.current().min_size
        })
    }

    pub fn app_id(&self) -> Option<String> {
        with_states(self.surface(), |states| {
            let window = states.data_map.get::<XdgToplevelSurfaceData>().unwrap();
            window.lock().unwrap().app_id.clone()
        })
    }

    pub fn hide_window(&mut self, is_hidden: bool) {
        let window = self.windows.get_mut(&self.current);
        let window = window.expect("the app has no such window");
        window.is_hidden = is_hidden;
        if !is_hidden {
            self.callbacks.append(&mut window.held);
            self.next_frame();
        }
    }

    /// Tells the app to draw the next frame.
    pub fn next_frame(&mut self) {
        let time = self.time();
        for callback in mem::take(&mut self.callbacks) {
            callback.done(time);
        }
    }

    /// The current one, if it's open.
    pub fn find_window(&self) -> Option<&Window> {
        self.windows.get(&self.current)
    }

    pub fn find_window_mut(&mut self) -> Option<&mut Window> {
        self.windows.get_mut(&self.current)
    }

    fn window(&self) -> &Window {
        self.find_window().expect("the app has no such window")
    }

    fn surface(&self) -> &WlSurface {
        self.window().toplevel.wl_surface()
    }

    fn find_toplevel(&mut self, toplevel: &ToplevelSurface) -> Option<&mut Window> {
        let mut windows = self.windows.values_mut();
        windows.find(|window| window.toplevel == *toplevel)
    }

    fn number(&self, surface: &WlSurface) -> Option<u32> {
        let mut windows = self.windows.iter();
        windows
            .find(|(_, window)| window.toplevel.wl_surface() == surface)
            .map(|(number, _)| *number)
    }

    fn time(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }

    /// Copies a frame from the GPU.
    fn read(&mut self, buffer: &WlBuffer) -> Picture {
        let dmabuf = get_dmabuf(buffer).expect("the app didn't draw on the GPU");
        let texture = self
            .renderer
            .import_dmabuf(dmabuf, None)
            .expect("failed to open the app's frame");
        let mapping = self
            .renderer
            .copy_texture(
                &texture,
                Rectangle::from_size(texture.size()),
                // Red, green, blue and alpha, in the order they're in memory.
                Fourcc::Abgr8888,
            )
            .expect("failed to copy the app's frame");
        let pixels = self
            .renderer
            .map_texture(&mapping)
            .expect("failed to read the app's frame");
        let picture = Picture::new(texture.width(), texture.height(), pixels.to_vec());
        // Dropping the copy only queues it to be freed. That happens on renders, which there are
        // none of here, or when asked to. It also frees what was kept of buffers that are gone.
        drop(mapping);
        self.renderer
            .cleanup_texture_cache()
            .expect("failed to free what the app's frame was read with");
        picture
    }
}

/// Which part of its surface a window is.
fn geometry(surface: &WlSurface) -> Option<Rectangle<i32, Logical>> {
    with_states(surface, |states| {
        let mut state = states.cached_state.get::<SurfaceCachedState>();
        state.current().geometry
    })
}

fn without_shadow(surface: &WlSurface, picture: &Picture, scale: f64) -> Picture {
    let Some(area) = geometry(surface) else {
        return picture.clone();
    };
    let area = area.to_f64().to_physical(scale).to_i32_round::<i32>();
    let start = (area.loc.x.max(0) as u32, area.loc.y.max(0) as u32);
    // The first frame may have another scale.
    let size = (
        (area.size.w as u32).min(picture.width().saturating_sub(start.0)),
        (area.size.h as u32).min(picture.height().saturating_sub(start.1)),
    );
    picture.part(start, size)
}

fn add_screen(display: &DisplayHandle, name: &str, size: Size<i32, Logical>, scale: f64) -> Output {
    let properties = PhysicalProperties {
        size: (0, 0).into(),
        subpixel: Subpixel::Unknown,
        make: "test".to_owned(),
        model: name.to_owned(),
    };
    let screen = Output::new(name.to_owned(), properties);
    let mode = ScreenMode {
        size: size.to_f64().to_physical(scale).to_i32_round(),
        refresh: 60_000,
    };
    let scale = Scale::Fractional(scale);
    screen.change_current_state(Some(mode), Some(Transform::Normal), Some(scale), None);
    screen.set_preferred(mode);
    screen.create_global::<Compositor>(display);
    screen
}

/// Opens the first real GPU, with no screen attached, and returns its device
/// number too.
fn open_gpu() -> (GlesRenderer, u64) {
    let (device, path) = EGLDevice::enumerate()
        .expect("failed to list the GPUs")
        .find_map(|device| {
            let path = device.render_device_path().ok()?;
            Some((device, path))
        })
        .expect("the tests need a GPU");
    let number = path
        .metadata()
        .expect("failed to read the GPU's device number")
        .rdev();
    // SAFETY: nothing else in the process uses EGL, and the context is only used
    // on the thread that creates it, since the renderer can't leave it.
    let renderer = unsafe {
        let display = EGLDisplay::new(device).expect("failed to open the GPU");
        let context = EGLContext::new(&display).expect("failed to create a GPU context");
        GlesRenderer::new(context).expect("failed to create a renderer")
    };
    (renderer, number)
}

/// What Smithay keeps for the app's connection.
#[derive(Default)]
pub struct Client {
    compositor: CompositorClientState,
}

impl ClientData for Client {}

impl CompositorHandler for Compositor {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }

    fn client_compositor_state<'a>(
        &self,
        client: &'a wayland_server::Client,
    ) -> &'a CompositorClientState {
        &client.get_data::<Client>().unwrap().compositor
    }

    fn commit(&mut self, surface: &WlSurface) {
        // Mouse cursors are surfaces too.
        let Some(number) = self.number(surface) else {
            return;
        };
        // A window starts with an empty commit, to ask how big it is.
        let toplevel = &self.windows[&number].toplevel;
        if !toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
            self.give_keyboard(Some(surface.clone()));
            return;
        }

        let (buffer, callbacks) = with_states(surface, |states| {
            let mut attributes = states.cached_state.get::<SurfaceAttributes>();
            let attributes = attributes.current();
            (
                attributes.buffer.take(),
                mem::take(&mut attributes.frame_callbacks),
            )
        });
        match buffer {
            Some(BufferAssignment::NewBuffer(buffer)) => {
                let picture = self.copies_frames.then(|| self.read(&buffer));
                let window = self.windows.get_mut(&number).unwrap();
                if let Some(picture) = picture {
                    let surroundings = picture;
                    let picture = without_shadow(surface, &surroundings, self.scale);
                    // An app can draw before it knows the scale.
                    let is_expected = window.size.is_none_or(|size| {
                        let size = size.to_f64().to_physical(self.scale).to_i32_round::<i32>();
                        (picture.width() as i32, picture.height() as i32) == (size.w, size.h)
                    });
                    if is_expected {
                        window.picture = Some(picture);
                        window.surroundings = Some(surroundings);
                    }
                }
                window.frames += 1;
                buffer.release();
            }
            Some(BufferAssignment::Removed) => {
                self.windows.get_mut(&number).unwrap().picture = None;
            }
            None => {}
        }
        // The frame is on screen, so the app can draw the next one.
        let window = self.windows.get_mut(&number).unwrap();
        if window.is_hidden {
            window.held.extend(callbacks);
            return;
        }
        self.callbacks.extend(callbacks);
        if !self.is_paced {
            self.next_frame();
        }
    }
}

impl XdgShellHandler for Compositor {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell
    }

    fn new_toplevel(&mut self, window: ToplevelSurface) {
        // The others have the size that the app gives them.
        let size = self.size.filter(|_| self.windows.is_empty());
        window.with_pending_state(|state| {
            state.size = size;
            state.states.set(xdg_toplevel::State::Activated);
        });
        self.screens[0].enter(window.wl_surface());
        self.windows
            .insert(self.opened_windows, Window::new(window, size));
        self.opened_windows += 1;
    }

    fn toplevel_destroyed(&mut self, window: ToplevelSurface) {
        self.windows.retain(|_, other| other.toplevel != window);
        // Desktops give the keyboard back to the window that had it before.
        if self.keyboard.current_focus().as_ref() == Some(window.wl_surface()) {
            let last = self.windows.values().max_by_key(|window| window.focused);
            let last = last.map(|window| window.toplevel.wl_surface().clone());
            self.give_keyboard(last);
        }
    }

    fn maximize_request(&mut self, window: ToplevelSurface) {
        self.set_state(&window, xdg_toplevel::State::Maximized, true);
    }

    fn unmaximize_request(&mut self, window: ToplevelSurface) {
        self.set_state(&window, xdg_toplevel::State::Maximized, false);
    }

    fn fullscreen_request(&mut self, window: ToplevelSurface, _: Option<WlOutput>) {
        self.set_state(&window, xdg_toplevel::State::Fullscreen, true);
    }

    fn unfullscreen_request(&mut self, window: ToplevelSurface) {
        self.set_state(&window, xdg_toplevel::State::Fullscreen, false);
    }

    fn minimize_request(&mut self, window: ToplevelSurface) {
        if let Some(window) = self.find_toplevel(&window) {
            window.is_minimized = true;
        }
    }

    fn move_request(&mut self, window: ToplevelSurface, _: WlSeat, _: Serial) {
        if let Some(window) = self.find_toplevel(&window) {
            window.moves += 1;
        }
    }

    fn resize_request(&mut self, window: ToplevelSurface, _: WlSeat, _: Serial, edge: ResizeEdge) {
        if let Some(window) = self.find_toplevel(&window) {
            window.resized.push(edge);
        }
    }

    fn show_window_menu(
        &mut self,
        window: ToplevelSurface,
        _: WlSeat,
        _: Serial,
        position: Point<i32, Logical>,
    ) {
        let area = geometry(window.wl_surface()).unwrap_or_default();
        let position = position - area.loc;
        if let Some(window) = self.find_toplevel(&window) {
            window.menu = Some((position.x, position.y));
        }
    }

    fn new_popup(&mut self, _: PopupSurface, _: PositionerState) {
        unimplemented!("popups");
    }

    fn grab(&mut self, _: PopupSurface, _: WlSeat, _: Serial) {
        unimplemented!("popups");
    }

    fn reposition_request(&mut self, _: PopupSurface, _: PositionerState, _: u32) {
        unimplemented!("popups");
    }
}

impl XdgDecorationHandler for Compositor {
    fn new_decoration(&mut self, window: ToplevelSurface) {
        window.with_pending_state(|state| state.decoration_mode = Some(Mode::ServerSide));
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: Mode) {
        if let Some(window) = self.find_toplevel(&toplevel) {
            window.wants_title_bar = mode == Mode::ServerSide;
        }
        toplevel.with_pending_state(|state| state.decoration_mode = Some(mode));
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
    }

    fn unset_mode(&mut self, _: ToplevelSurface) {}
}

impl XdgForeignHandler for Compositor {
    fn xdg_foreign_state(&mut self) -> &mut XdgForeignState {
        &mut self.foreign
    }
}

impl XdgActivationHandler for Compositor {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.activation
    }

    fn request_activation(
        &mut self,
        token: XdgActivationToken,
        data: XdgActivationTokenData,
        surface: WlSurface,
    ) {
        self.activation.remove_token(&token);
        let mut windows = self.windows.values_mut();
        let window = windows.find(|window| *window.toplevel.wl_surface() == surface);
        let Some(window) = window else {
            return;
        };
        // Apps can make tokens themselves, which are only worth this.
        if data.client_id.is_some() {
            window.wants_attention = true;
            return;
        }
        window.is_minimized = false;
        self.use_keyboard_in(surface);
    }
}

impl DmabufHandler for Compositor {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }

    fn dmabuf_imported(&mut self, _: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        if self.renderer.import_dmabuf(&dmabuf, None).is_ok() {
            // It fails only if the app is gone.
            let _ = notifier.successful::<Self>();
        } else {
            notifier.failed();
        }
    }
}

impl BufferHandler for Compositor {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}

impl FractionalScaleHandler for Compositor {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        with_states(&surface, |states| {
            with_fractional_scale(states, |scale| scale.set_preferred_scale(self.scale));
        });
    }
}

impl OutputHandler for Compositor {}

impl ShmHandler for Compositor {
    fn shm_state(&self) -> &ShmState {
        &self.shm
    }
}

/// The middle of a pixel.
fn middle(x: i32, y: i32) -> Point<f64, Logical> {
    (f64::from(x) + 0.5, f64::from(y) + 0.5).into()
}

impl SeatHandler for Compositor {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seats
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, window: Option<&WlSurface>) {
        let app = window.and_then(Resource::client);
        set_data_device_focus(&self.display, seat, app.clone());
        set_primary_focus(&self.display, seat, app);
    }

    fn cursor_image(&mut self, _: &Seat<Self>, image: CursorImageStatus) {
        self.cursor = match image {
            CursorImageStatus::Named(icon) => Some(icon.name()),
            _ => None,
        };
    }
}

impl SelectionHandler for Compositor {
    type SelectionUserData = Option<Offered>;

    fn new_selection(
        &mut self,
        target: SelectionTarget,
        source: Option<SelectionSource>,
        _: Seat<Self>,
    ) {
        if source.is_some() {
            self.offers.push(target);
        }
    }

    fn send_selection(
        &mut self,
        _: SelectionTarget,
        kind: String,
        to: OwnedFd,
        _: Seat<Self>,
        data: &Self::SelectionUserData,
    ) {
        match data.clone() {
            Some(data) => write(data, kind, to),
            None => self.unanswered.push(to),
        }
    }
}

impl DataDeviceHandler for Compositor {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device
    }
}

impl PrimarySelectionHandler for Compositor {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary_selection
    }
}

// Nothing is dragged out of apps.
impl ClientDndGrabHandler for Compositor {}

impl ServerDndGrabHandler for Compositor {
    fn action(&mut self, action: DndAction, _: Seat<Self>) {
        self.takes_drag = !action.is_empty();
    }

    fn send(&mut self, kind: String, to: OwnedFd, _: Seat<Self>) {
        write(self.dragged.clone(), kind, to);
    }

    fn finished(&mut self, _: Seat<Self>) {
        self.finished_drops += 1;
    }
}

fn offered(data: &[(&str, &[u8])]) -> Offered {
    let data = data.iter();
    Arc::new(
        data.map(|(kind, data)| ((*kind).to_owned(), data.to_vec()))
            .collect(),
    )
}

/// Doesn't wait until the app has read it.
fn write(data: Offered, kind: String, to: OwnedFd) {
    thread::spawn(move || {
        let _ = File::from(to).write_all(&data[&kind]);
    });
}

// Cursors need it, but there are no tablets.
impl TabletSeatHandler for Compositor {}

delegate_compositor!(Compositor);
delegate_cursor_shape!(Compositor);
delegate_data_device!(Compositor);
delegate_dmabuf!(Compositor);
delegate_fractional_scale!(Compositor);
delegate_output!(Compositor);
delegate_primary_selection!(Compositor);
delegate_seat!(Compositor);
delegate_shm!(Compositor);
delegate_viewporter!(Compositor);
delegate_xdg_activation!(Compositor);
delegate_xdg_decoration!(Compositor);
delegate_xdg_foreign!(Compositor);
delegate_xdg_shell!(Compositor);
