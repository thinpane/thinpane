//! A window of the app: what's in it, and what the user does with it.

mod closing;
mod editing;
mod fingers;
mod keyboard;
mod menu;
mod mouse;
mod pull;

use std::{
    collections::HashSet,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use accesskit::ActionRequest;
use anyrender::{PaintScene, WindowRenderer, recording::Scene};
use anyrender_skia::SkiaWindowRenderer;
use kurbo::{Affine, Point, Size, Vec2};
use runtime::{
    ColorScheme, LayoutDirection, Modifiers, Offset, Preferences, ROOT_TAG, Runtime, ScrollPhase,
    WindowMetrics, WindowRequest, WindowShape, WindowState,
};
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, MouseScrollDelta, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    keyboard::PhysicalKey,
    window::{Fullscreen, UserAttentionType, Window, WindowId},
};

use closing::{Answer, Closing};
use pull::Pull;

use crate::{
    App,
    accessibility::Accessibility,
    appearance,
    blink::Blink,
    clipboard::Clipboard,
    delegate::{Place, Wake},
    downloads::Progress,
    fingers::Fingers,
    frames::Frames,
    image::ImageEvent,
    image_loader::{Failure, ImageLoader},
    input::Pointer,
    input_method::InputMethod,
    menu::Menu,
    paused::Paused,
    problem,
    shortcuts::Shortcuts,
    swipe::Swipe,
    tree::{Request, Throw, ViewTree},
};

/// How far an arrow key scrolls, in logical pixels.
const SCROLL_STEP: f64 = 50.0;

/// How far one click of a mouse wheel does. On Windows, that's as in Chromium.
const WHEEL_STEP: f64 = if cfg!(windows) { 100.0 } else { 50.0 };

/// A window of the app, and what's in it.
pub struct OpenWindow {
    /// The app's.
    runtime: Rc<Runtime>,
    /// Why there's no app, which the window shows then.
    problem: Option<String>,
    /// While JavaScript is stopped at a breakpoint.
    paused: Option<Paused>,
    metrics: WindowMetrics,
    tree: ViewTree,
    pointer: Pointer,
    fingers: Fingers,
    shortcuts: Arc<Mutex<Shortcuts>>,
    /// The keys that are held after a shortcut, which nothing else hears of.
    shortcut_keys: HashSet<PhysicalKey>,
    /// While fingers on a touchpad scroll.
    swipe: Option<Swipe>,
    /// When fingers on a touchpad started to move, if that came before how far they did.
    swipe_start: Option<Instant>,
    /// While they do, unless they already scrolled something.
    pull: Option<Pull>,
    renderer: SkiaWindowRenderer,
    accessibility: Accessibility,
    title: String,
    closing: Closing,
    /// What the app knows of it.
    state: WindowState,
    /// Whether nothing of the window can be seen, as far as the system tells.
    is_occluded: bool,
    /// Whether it has the keyboard.
    is_focused: bool,
    blink: Blink,
    frames: Frames,
    /// When something in it changes by itself.
    next_change: Option<Instant>,
    input_method: InputMethod,
    /// The app's.
    clipboard: Rc<Clipboard>,
    /// While it's open, the mouse and the keyboard are only for it.
    menu: Option<Menu>,
    proxy: EventLoopProxy<Wake>,
    /// What the menu looks like.
    color_scheme: ColorScheme,
    window: Arc<Window>,
}

/// What stays when the app in a window starts again.
pub struct WindowParts {
    pointer: Pointer,
    shortcut_keys: HashSet<PhysicalKey>,
    renderer: SkiaWindowRenderer,
    accessibility: Accessibility,
    is_occluded: bool,
    is_focused: bool,
    input_method: InputMethod,
    window: Arc<Window>,
}

/// What a window has of its app.
pub struct AppParts {
    pub runtime: Rc<Runtime>,
    pub clipboard: Rc<Clipboard>,
    pub shortcuts: Arc<Mutex<Shortcuts>>,
    pub metrics: WindowMetrics,
}

impl WindowParts {
    /// A window that was just made.
    pub fn new(window: Arc<Window>, accessibility: Accessibility) -> Self {
        let size = window.inner_size();
        let mut renderer = SkiaWindowRenderer::new();
        // On desktop this finishes before returning.
        renderer.resume(window.clone(), size.width, size.height, || {});
        assert!(renderer.complete_resume(), "the renderer didn't start");
        Self {
            pointer: Pointer::default(),
            shortcut_keys: HashSet::new(),
            renderer,
            accessibility,
            is_occluded: false,
            is_focused: false,
            input_method: InputMethod::default(),
            window,
        }
    }

    pub fn window(&self) -> &Window {
        &self.window
    }
}

/// What a window is like when it opens.
pub struct Opening<'a> {
    /// The tag of its root view, by which the app knows it.
    pub root: i32,
    pub title: &'a str,
    pub shape: WindowShape,
    /// The app's choice, if it doesn't follow the system.
    pub color_scheme: Option<ColorScheme>,
}

/// Makes a window for an app, without anything in it.
pub fn create(
    event_loop: &ActiveEventLoop,
    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))] app: &App,
    opening: &Opening,
    preferences: &Preferences,
    proxy: EventLoopProxy<Wake>,
) -> (Arc<Window>, Accessibility) {
    let WindowShape {
        width,
        height,
        min_width,
        min_height,
    } = opening.shape;
    let theme = appearance::theme(preferences.color_scheme, opening.color_scheme);
    let attributes = Window::default_attributes()
        .with_title(opening.title)
        .with_inner_size(LogicalSize::new(width, height))
        .with_min_inner_size(LogicalSize::new(min_width, min_height))
        .with_theme(theme)
        // Assistive tools have to know of it before it's shown.
        .with_visible(false);
    // How the desktop finds the app's name and icon. It's the same for X11.
    #[cfg(target_os = "linux")]
    let attributes = WindowAttributesExtWayland::with_name(attributes, app.id, app.id);
    let window = event_loop
        .create_window(attributes)
        .expect("failed to create a window");
    let accessibility = Accessibility::new(event_loop, &window, opening.root, proxy);
    window.set_visible(true);
    (Arc::new(window), accessibility)
}

impl OpenWindow {
    /// Puts an app in a window, which has nothing in it yet.
    pub fn new(
        opening: &Opening,
        app: AppParts,
        parts: WindowParts,
        preferences: &Preferences,
        proxy: EventLoopProxy<Wake>,
    ) -> Self {
        let mut tree = ViewTree::new(opening.root);
        tree.reduces_motion = preferences.reduced_motion;
        parts.window.request_redraw();
        Self {
            runtime: app.runtime,
            problem: None,
            paused: None,
            metrics: app.metrics,
            tree,
            pointer: parts.pointer,
            fingers: Fingers::default(),
            shortcuts: app.shortcuts,
            shortcut_keys: parts.shortcut_keys,
            swipe: None,
            swipe_start: None,
            pull: None,
            renderer: parts.renderer,
            accessibility: parts.accessibility,
            title: opening.title.to_owned(),
            // The app opened the others, so only it can close them.
            closing: Closing::new(opening.root != ROOT_TAG),
            state: WindowState::default(),
            is_occluded: parts.is_occluded,
            is_focused: parts.is_focused,
            blink: Blink::default(),
            frames: Frames::default(),
            next_change: None,
            input_method: parts.input_method,
            clipboard: app.clipboard,
            menu: None,
            proxy,
            color_scheme: opening.color_scheme.unwrap_or(preferences.color_scheme),
            window: parts.window,
        }
    }

    /// Takes the app out of it, to put another one in.
    pub fn into_parts(self, title: &str, preferences: &Preferences) -> WindowParts {
        let mut input_method = self.input_method;
        input_method.set_field(&self.window, None, None);
        self.window.set_title(title);
        self.window
            .set_theme(appearance::theme(preferences.color_scheme, None));
        WindowParts {
            pointer: self.pointer.for_new_app(),
            shortcut_keys: self.shortcut_keys,
            renderer: self.renderer,
            accessibility: self.accessibility,
            is_occluded: self.is_occluded,
            is_focused: self.is_focused,
            input_method,
            window: self.window,
        }
    }

    /// Has to be called before it closes without the app.
    pub fn leave_app(&mut self) {
        self.let_go_of_all();
        self.mouse_left();
    }

    /// The tag of its root view.
    pub fn root(&self) -> i32 {
        self.tree.root
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn direction(&self) -> LayoutDirection {
        self.metrics.direction
    }

    /// Whether some of it can be seen, as far as the system tells.
    pub fn is_shown(&self) -> bool {
        let size = self.window.inner_size();
        let is_minimized = size.width == 0 || size.height == 0;
        !self.is_occluded && !is_minimized
    }

    /// Whether it has the keyboard.
    pub fn is_focused(&self) -> bool {
        self.is_focused
    }

    /// Whether there are assistive tools.
    pub fn is_assisted(&self) -> bool {
        self.accessibility.is_used()
    }

    pub fn awaits_images(&self) -> bool {
        self.tree.awaits_images()
    }

    pub fn show_problem(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    pub fn has_problem(&self) -> bool {
        self.problem.is_some()
    }

    pub fn set_paused(&mut self, is_paused: bool, font_scale: f32) {
        let (text, scale) = (self.runtime.text(), self.window.scale_factor());
        self.paused = is_paused.then(|| Paused::new(text, font_scale, scale));
        self.window.request_redraw();
    }

    /// Whether JavaScript is stopped at a breakpoint.
    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }

    /// The app needs a frame.
    pub fn request_frame(&mut self) {
        if self.frames.request(Instant::now()) {
            self.window.request_redraw();
        }
    }

    /// Nothing looks different, so it doesn't take a frame.
    pub fn report_image_progress(&mut self) {
        for (tag, event) in self.tree.image_progress() {
            self.report_image(tag, &event);
        }
    }

    pub fn announce(&mut self, text: &str, is_urgent: bool) {
        if self.accessibility.announce(text, is_urgent) {
            self.update_accessibility();
        }
    }

    pub fn paste_text(&mut self, place: Place, text: &str) {
        match place {
            Place::Field(tag) => self.tree.paste_into_field(tag, text),
            Place::Point(position) => self.tree.paste_at(position, text),
        }
        self.report_text();
    }

    pub fn set_reduced_motion(&mut self, is_reduced: bool) {
        self.tree.reduces_motion = is_reduced;
    }

    /// `chosen` is the app's choice, if it doesn't follow the system.
    pub fn set_color_scheme(&mut self, system: ColorScheme, chosen: Option<ColorScheme>) {
        self.color_scheme = chosen.unwrap_or(system);
        self.window.set_theme(appearance::theme(system, chosen));
    }

    /// Does what the app wants of the window. Opening and closing it isn't up to the window.
    pub fn handle_request(&mut self, request: WindowRequest, app_title: &str) {
        match request {
            WindowRequest::SetTitle(title) => {
                self.title = title.unwrap_or_else(|| app_title.to_owned());
                self.window.set_title(&self.title);
                self.update_accessibility();
            }
            WindowRequest::AskBeforeClosing(asks) => self.closing.asks = asks,
            WindowRequest::Asked => self.closing.answered(),
            WindowRequest::Open(..) | WindowRequest::Close => {}
            WindowRequest::Minimize => self.window.set_minimized(true),
            WindowRequest::Maximize(is_maximized) => self.window.set_maximized(is_maximized),
            WindowRequest::FullScreen(is_full_screen) => {
                // On the screen it's on.
                let full_screen = is_full_screen.then_some(Fullscreen::Borderless(None));
                self.window.set_fullscreen(full_screen);
            }
        }
    }

    /// The user wants to close it. Returns whether that's not up to the app, or it's stuck.
    pub fn request_close(&mut self) -> bool {
        match self.closing.request(Instant::now()) {
            Answer::Close => return true,
            Answer::AskApp => self.runtime.ask_to_close(self.root()),
            Answer::Wait => {}
        }
        false
    }

    /// Does what doesn't wait for a frame, and returns when something in it changes by
    /// itself.
    pub fn check_time(&mut self) -> Option<Instant> {
        let now = Instant::now();
        self.check_held_finger(now);
        if self.tree.bars.take_due(now) {
            self.window.request_redraw();
        }
        self.next_change = self
            .blink
            .next(Instant::now())
            .into_iter()
            .chain(self.frames.next())
            .chain(self.fingers.next_hold())
            .chain(self.tree.bars.next())
            .min();
        self.next_change
    }

    /// Has the desktop tell the user to look at it, in its own way.
    pub fn ask_for_attention(&self) {
        let kind = UserAttentionType::Critical;
        self.window.request_user_attention(Some(kind));
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// Has to be called when time has passed.
    pub fn redraw_if_due(&self) {
        if self.next_change.is_some_and(|next| next <= Instant::now()) {
            self.window.request_redraw();
        }
    }

    /// Has to be called with all events, before anything else is done with them.
    pub fn tell_assistance(&mut self, event: &WindowEvent) {
        self.accessibility.handle(&self.window, event);
    }

    /// Whether an event is a press that lets JavaScript go on, as the app can't hear of it.
    pub fn resumes(&self, event: &WindowEvent) -> bool {
        self.paused.is_some()
            && match event {
                WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
                WindowEvent::Touch(touch) => touch.phase == TouchPhase::Started,
                _ => false,
            }
    }

    /// Does what the user wants with an event that's only about the window.
    pub fn handle(&mut self, event: WindowEvent, font_scale: f32) {
        match event {
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.resize(font_scale)
            }
            WindowEvent::Moved(_) => self.report_metrics(font_scale),
            // Frames aren't drawn while the window is hidden, so one is needed
            // when it shows again.
            WindowEvent::Occluded(is_occluded) => {
                self.is_occluded = is_occluded;
                if !is_occluded {
                    self.frames.forget();
                    self.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position: LogicalPosition<f64> =
                    position.to_logical(self.window.scale_factor());
                self.mouse_moved(Point::new(position.x, position.y));
            }
            WindowEvent::CursorLeft { .. } => self.mouse_left(),
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.pointer.set_modifiers(Modifiers {
                    ctrl: state.control_key(),
                    shift: state.shift_key(),
                    alt: state.alt_key(),
                    meta: state.super_key(),
                });
            }
            // The app can't hear of it now.
            WindowEvent::MouseInput { .. } if self.paused.is_some() => {}
            WindowEvent::MouseInput { state, button, .. } => match state {
                ElementState::Pressed => self.press_mouse(button),
                ElementState::Released => self.release_mouse(button),
            },
            WindowEvent::Touch(touch) => self.handle_finger(&touch),
            WindowEvent::KeyboardInput {
                event,
                // Those only repeat what was already pressed.
                is_synthetic: false,
                ..
            } => match event.state {
                ElementState::Pressed => self.press_key(&event),
                ElementState::Released => self.release_key(&event),
            },
            WindowEvent::Ime(event) => self.handle_input_method(event),
            WindowEvent::MouseWheel { delta, phase, .. } => self.scroll(delta, phase),
            WindowEvent::Focused(is_focused) => {
                if is_focused {
                    self.runtime.window_focused(self.root());
                } else {
                    self.let_go_of_all();
                }
                self.is_focused = is_focused;
                self.report_metrics(font_scale);
                if self.tree.cursor().is_some() {
                    self.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    /// Lets go of everything that's held, as the end of that may never come.
    fn let_go_of_all(&mut self) {
        self.close_menu();
        self.tree.release_scrollbar();
        self.pointer.cancel(&self.tree, &self.runtime);
        self.cancel_fingers();
        self.shortcut_keys.clear();
    }

    pub fn resize(&mut self, font_scale: f32) {
        self.close_menu();
        self.frames.forget();
        self.report_metrics(font_scale);
        self.report_state();
        self.window.request_redraw();
    }

    /// There's no event for another screen, so it's also called when the window may have
    /// moved to one.
    pub fn report_metrics(&mut self, font_scale: f32) {
        let metrics = metrics(&self.window, font_scale, self.metrics.direction);
        // A minimized window on Windows has no size. The app keeps its layout.
        if metrics != self.metrics && metrics.width > 0.0 && metrics.height > 0.0 {
            self.metrics = metrics;
            self.runtime.resize(self.root(), metrics);
        }
    }

    pub fn report_state(&mut self) {
        let state = WindowState {
            is_maximized: self.window.is_maximized(),
            is_full_screen: self.window.fullscreen().is_some(),
        };
        if state != self.state {
            self.state = state;
            self.runtime.set_window_state(self.root(), state);
        }
    }

    /// `runs_app` is whether animations and what else waits for a frame run with those of
    /// this window.
    pub fn draw(&mut self, images: &mut ImageLoader, runs_app: bool) {
        let physical = self.window.inner_size();
        if physical.width == 0 || physical.height == 0 {
            return;
        }
        let is_compared = self.frames.start();
        if runs_app {
            self.runtime.start_frame();
        }
        self.tree.set_assisted(self.accessibility.is_used());
        // Changes wait for the next frame, so that several can share it.
        self.tree.apply(self.runtime.take_transaction(self.root()));
        if runs_app {
            self.runtime.run_animations();
        }
        let now = Instant::now();
        let is_gliding = self.tree.move_glides(now);
        if is_gliding {
            // What's under a mouse that selects is another text now.
            self.drag_text();
        }
        self.report_scrolling();
        // What animations changed and what follows the scrolling.
        self.tree.apply(self.runtime.take_transaction(self.root()));
        let is_moving = self.tree.move_modals(now) || is_gliding;
        // The app may have taken the focus from its field, or removed the text.
        let text = self.tree.menu().map(|(text, _)| text);
        if self
            .menu
            .as_ref()
            .is_some_and(|menu| text != Some(menu.text))
        {
            self.close_menu();
        }
        self.tree.measure_composition();
        self.report_editing();
        self.report_focus();
        self.update_input_method();
        if let Some(area) = self.tree.cursor_area() {
            self.input_method.set_area(&self.window, area);
        }
        let cursor = self.tree.cursor().filter(|_| self.is_focused);
        self.tree.shows_cursor = self.blink.update(cursor, now);
        if self.menu.is_none() && !self.tree.is_dragging_scrollbar() {
            self.pointer.follow_views(&self.tree, &self.runtime);
            self.pointer.update_cursor(&self.window);
            self.tree
                .hover_scrollbar(self.pointer.target(), self.pointer.position());
        }
        let is_moving = self.tree.bars.update(now, !self.tree.reduces_motion) || is_moving;
        let scale = self.window.scale_factor();
        for (tag, event) in self.tree.load_images(images, scale) {
            self.report_image(tag, &event);
        }
        self.update_accessibility();
        self.renderer.set_size(physical.width, physical.height);
        let size: LogicalSize<f64> = physical.to_logical(scale);
        let size = Size::new(size.width, size.height);
        if let Some(problem) = &self.problem {
            self.window.pre_present_notify();
            let text = self.runtime.text();
            let font_scale = self.metrics.font_scale;
            self.renderer
                .render(|scene| problem::draw(problem, text, scene, size, scale, font_scale));
            return;
        }
        // While the window is hidden, one that waits to be shown stops the next.
        if is_compared && !is_moving && !self.is_occluded {
            let mut scene = Scene::default();
            draw_window(
                &self.tree,
                self.menu.as_ref(),
                self.paused.as_ref(),
                &mut scene,
                size,
                scale,
            );
            if self.frames.is_shown(scene) {
                self.frames.leave_out(Instant::now(), self.frame_interval());
                if self.tree.wants_images() {
                    self.window.request_redraw();
                }
                return;
            }
        } else {
            self.frames.forget();
        }
        self.window.pre_present_notify();
        let (tree, menu, paused) = (&self.tree, self.menu.as_ref(), self.paused.as_ref());
        self.renderer
            .render(|scene| draw_window(tree, menu, paused, scene, size, scale));
        if is_moving || self.tree.wants_images() {
            self.window.request_redraw();
        }
    }

    /// How long the screen shows each frame.
    fn frame_interval(&self) -> Duration {
        let monitor = self.window.current_monitor();
        let rate = monitor.and_then(|monitor| monitor.refresh_rate_millihertz());
        let rate = rate.filter(|rate| *rate > 0).unwrap_or(60_000);
        Duration::from_secs(1000) / rate
    }

    pub fn assist(&mut self, request: &ActionRequest) {
        if let Some(menu) = &mut self.menu {
            let pressed = menu.perform(request.action, request.target_node);
            self.use_menu(pressed);
            return;
        }
        match self.tree.perform(request) {
            Some(Request::Press(tag)) => self.runtime.activate(tag),
            Some(Request::Action(tag, name)) => self.runtime.accessibility_action(tag, &name),
            // It may have moved the focus.
            None => self.report_text(),
        }
    }

    pub fn update_accessibility(&mut self) {
        let scale = self.window.scale_factor();
        let size: LogicalSize<f64> = self.window.inner_size().to_logical(scale);
        let size = Size::new(size.width, size.height);
        self.accessibility
            .update(&self.tree, self.menu.as_ref(), &self.title, size, scale);
    }

    fn scroll(&mut self, delta: MouseScrollDelta, phase: TouchPhase) {
        let (delta, is_drag) = match delta {
            MouseScrollDelta::LineDelta(x, y) => {
                (Vec2::new(x.into(), y.into()) * WHEEL_STEP, false)
            }
            MouseScrollDelta::PixelDelta(delta) => {
                let delta = delta.to_logical::<f64>(self.window.scale_factor());
                (Vec2::new(delta.x, delta.y), true)
            }
        };
        let is_pull = is_drag && self.move_pull(delta, phase);
        if is_pull || self.menu.is_some() {
            return;
        }
        let now = Instant::now();
        if phase == TouchPhase::Started {
            self.swipe_start = (delta == Vec2::ZERO).then_some(now);
        }
        // A finger moves it directly, but a wheel jumps.
        let start = (!is_drag).then_some(now);
        // It says how the content moves, which is the other way.
        if let Some(tag) = self
            .pointer
            .position()
            .and_then(|position| self.tree.scroll(position, -delta, start))
        {
            if is_drag && self.swipe.is_none() {
                let mut swipe = Swipe::new(tag);
                if let Some(start) = self.swipe_start.take() {
                    swipe.move_by(Vec2::ZERO, start);
                }
                self.swipe = Some(swipe);
                // It may have stopped something.
                self.report_scrolling();
                self.report_scroll_phase(tag, ScrollPhase::DragStart);
            }
            // What's under a mouse that selects is another text now.
            self.drag_text();
            self.window.request_redraw();
        }
        if is_drag && let Some(swipe) = &mut self.swipe {
            swipe.move_by(-delta, now);
            self.pull = None;
        } else if is_drag {
            self.start_pull(delta);
        }
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
            && let Some(swipe) = self.swipe.take()
        {
            self.end_swipe(swipe, now);
        }
    }

    fn end_swipe(&mut self, swipe: Swipe, now: Instant) {
        let tag = swipe.tag;
        let velocity = if cfg!(target_os = "macos") {
            // It goes on sending movements by itself.
            Vec2::ZERO
        } else {
            swipe.velocity(now)
        };
        let thrown = self.pointer.position().map_or_else(Vec::new, |position| {
            self.tree.throw(position, velocity, now)
        });
        self.report_swipe_end(tag, &thrown);
    }

    /// Has to be called with the first view that a swipe scrolled, and those that go on.
    fn report_swipe_end(&mut self, tag: i32, thrown: &[Throw]) {
        self.report_scrolling();
        if let Some(scroll) = self.tree.scroll_offset(tag) {
            let (velocity, target) = thrown
                .iter()
                .find(|throw| throw.tag == tag)
                .map_or((Vec2::ZERO, scroll), |throw| (throw.velocity, throw.target));
            // React Native has it in milliseconds.
            self.runtime.scroll_let_go(
                tag,
                offset(scroll),
                offset(velocity / 1000.0),
                offset(target),
            );
        }
        for throw in thrown {
            self.report_scroll_phase(throw.tag, ScrollPhase::MomentumStart);
            self.window.request_redraw();
        }
    }

    fn report_scroll_phase(&self, tag: i32, phase: ScrollPhase) {
        if let Some(scroll) = self.tree.scroll_offset(tag) {
            self.runtime.scroll_phase(tag, phase, offset(scroll));
        }
    }

    fn report_scrolling(&mut self) {
        for (tag, scroll) in self.tree.take_scrolled() {
            self.runtime.scrolled(tag, offset(scroll));
        }
        for tag in self.tree.take_arrived() {
            self.report_scroll_phase(tag, ScrollPhase::MomentumEnd);
        }
    }

    fn report_image(&self, tag: i32, event: &ImageEvent) {
        match event {
            ImageEvent::Started => self.runtime.image_loading(tag),
            ImageEvent::Progressed(Progress { loaded, total }) => {
                self.runtime.image_progressed(tag, *loaded, *total);
            }
            ImageEvent::Loaded(uri, size) => self.runtime.image_loaded(tag, uri, *size),
            ImageEvent::Failed(Failure { reason, status }) => {
                eprintln!("warning: {reason}");
                self.runtime.image_failed(tag, reason, *status);
            }
        }
    }
}

fn draw_window(
    tree: &ViewTree,
    menu: Option<&Menu>,
    paused: Option<&Paused>,
    scene: &mut impl PaintScene,
    size: Size,
    scale: f64,
) {
    let transform = Affine::scale(scale);
    tree.draw(scene, size, transform);
    if let Some(menu) = menu {
        menu.draw(scene, transform);
    }
    if let Some(paused) = paused {
        paused.draw(scene, size, transform);
    }
}

fn offset(scroll: Vec2) -> Offset {
    Offset {
        x: scroll.x as f32,
        y: scroll.y as f32,
    }
}

pub fn metrics(window: &Window, font_scale: f32, direction: LayoutDirection) -> WindowMetrics {
    let scale = window.scale_factor();
    let size: LogicalSize<f32> = window.inner_size().to_logical(scale);
    // Wayland only tells which one it is once the window is shown.
    let screen = window
        .current_monitor()
        .or_else(|| window.available_monitors().next())
        .map_or(size, |monitor| monitor.size().to_logical(scale));
    WindowMetrics {
        width: size.width,
        height: size.height,
        screen_width: screen.width,
        screen_height: screen.height,
        scale: scale as f32,
        font_scale,
        direction,
    }
}
