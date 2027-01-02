//! A window of the app: what's in it, and what the user does with it.

mod closing;
mod default_title_bar;
mod dragging;
mod editing;
mod fingers;
mod keyboard;
mod menu;
mod mouse;
mod pull;
mod resizing;
mod scrolling;
mod surroundings;
mod title_bar;

use std::{
    collections::HashMap,
    num::NonZero,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use accesskit::ActionRequest;
use anyrender::{
    AntiAliasing, CompositeAlphaMode, PaintScene, RendererConfig, WindowRenderer, recording::Scene,
};
use anyrender_skia::SkiaWindowRenderer;
use kurbo::{Affine, Point, Rect, Size, Vec2};
use peniko::{Color, Fill};
use thinpane_runtime::{
    ColorScheme, LayoutDirection, Modifiers, Paste, Preferences, ROOT_TAG, Runtime, WindowMetrics,
    WindowRequest, WindowShape, WindowState,
};
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowAttributesWayland;
use winit::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{ButtonSource, ElementState, PointerKind, PointerSource, TouchPhase, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::PhysicalKey,
    monitor::Fullscreen,
    window::{UserAttentionType, Window, WindowAttributes, WindowId},
};

use closing::{Answer, Closing};
use default_title_bar::DefaultTitleBar;
use dragging::Drag;
use pull::Pull;
use surroundings::Surroundings;
use title_bar::TitleBarPress;

use crate::{
    Background,
    accessibility::Accessibility,
    appearance,
    blink::Blink,
    delegate::{Place, Proxy, Wake},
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
    tree::{Request, ViewTree},
    window_buttons::Buttons,
    workers::Workers,
};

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
    /// The keys that are held after a shortcut or in a menu, which nothing else hears of, and
    /// the shortcuts they ran.
    shortcut_keys: HashMap<PhysicalKey, Option<i32>>,
    /// While fingers on a touchpad scroll.
    swipe: Option<Swipe>,
    /// When fingers on a touchpad started to move, if that came before how far they did.
    swipe_start: Option<Instant>,
    /// While they do, unless they already scrolled something.
    pull: Option<Pull>,
    renderer: SkiaWindowRenderer,
    accessibility: Accessibility,
    title: String,
    /// Whether the app draws the title bar.
    has_custom_title_bar: bool,
    title_bar_press: TitleBarPress,
    /// Ours, which is only there if the window needs it.
    title_bar: DefaultTitleBar,
    /// What's around the app, if that's up to us.
    surroundings: Surroundings,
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
    /// Reads what's pasted and dropped, one after the other.
    reading: Workers,
    /// What another app drags over it.
    drag: Option<Drag>,
    /// While it's open, the mouse and the keyboard are only for it.
    menu: Option<Menu>,
    proxy: Proxy,
    /// What the menu, our title bar and the background look like.
    color_scheme: ColorScheme,
    background: Background,
    window: Arc<dyn Window>,
}

/// What stays when the app in a window starts again.
pub struct WindowParts {
    pointer: Pointer,
    shortcut_keys: HashMap<PhysicalKey, Option<i32>>,
    renderer: SkiaWindowRenderer,
    accessibility: Accessibility,
    is_occluded: bool,
    is_focused: bool,
    input_method: InputMethod,
    window: Arc<dyn Window>,
}

/// What a window has of its app.
pub struct AppParts {
    pub runtime: Rc<Runtime>,
    pub shortcuts: Arc<Mutex<Shortcuts>>,
    pub metrics: WindowMetrics,
}

impl WindowParts {
    /// A window that was just made.
    pub fn new(window: Arc<dyn Window>, accessibility: Accessibility) -> Self {
        let size = window.surface_size();
        let mut config = RendererConfig::default();
        if MAY_DRAW_FRAME {
            config.base_color = Some(Color::TRANSPARENT);
            config.composite_alpha_mode = Some(CompositeAlphaMode::Transparent);
        }
        let mut renderer = SkiaWindowRenderer::with_options(config);
        // On desktop this finishes before returning.
        renderer.resume(
            Arc::new(Arc::clone(&window)),
            size.width,
            size.height,
            || {},
        );
        assert!(renderer.complete_resume(), "the renderer didn't start");
        Self {
            pointer: Pointer::default(),
            shortcut_keys: HashMap::new(),
            renderer,
            accessibility,
            is_occluded: false,
            is_focused: false,
            input_method: InputMethod::default(),
            window,
        }
    }

    pub fn window(&self) -> &dyn Window {
        &*self.window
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
    pub background: Background,
    /// Those of our title bar.
    pub buttons: Buttons,
}

/// Makes a window for an app, without anything in it.
pub fn create(
    event_loop: &dyn ActiveEventLoop,
    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))] app_id: &str,
    opening: &Opening,
    preferences: &Preferences,
    proxy: Proxy,
) -> (Arc<dyn Window>, Accessibility) {
    let WindowShape {
        width,
        height,
        min_width,
        min_height,
        has_custom_title_bar,
    } = opening.shape;
    let theme = appearance::theme(preferences.color_scheme, opening.color_scheme);
    let attributes = WindowAttributes::default()
        .with_title(opening.title)
        .with_surface_size(LogicalSize::new(width, height))
        .with_min_surface_size(LogicalSize::new(min_width, min_height))
        .with_theme(theme)
        // Assistive tools have to know of it before it's shown.
        .with_visible(false);
    let attributes = if has_custom_title_bar {
        title_bar::hide(attributes)
    } else {
        attributes
    };
    // How the desktop finds the app's name and icon.
    #[cfg(target_os = "linux")]
    let attributes = attributes.with_platform_attributes(Box::new(
        WindowAttributesWayland::default()
            .with_name(app_id, app_id)
            .with_client_side_decorations(false),
    ));
    let window = event_loop
        .create_window(attributes)
        .expect("failed to create a window");
    let window = Arc::<dyn Window>::from(window);
    // The renderer has to start with the size that the window keeps.
    let surroundings = surroundings(&*window, has_custom_title_bar, false);
    if surroundings.title_bar() > 0.0 {
        default_title_bar::make_room(&*window, opening.shape);
    }
    surroundings.apply(&*window);
    let accessibility = Accessibility::new(&*window, opening.root, proxy);
    window.set_visible(true);
    thinpane_native::internal::set_window(&window, window.clone());
    (window, accessibility)
}

impl OpenWindow {
    /// Puts an app in a window, which has nothing in it yet.
    pub fn new(
        opening: &Opening,
        app: AppParts,
        parts: WindowParts,
        preferences: &Preferences,
        proxy: Proxy,
    ) -> Self {
        let mut tree = ViewTree::new(opening.root);
        tree.reduces_motion = preferences.reduced_motion;
        tree.set_active(parts.is_focused);
        tree.set_frame_request({
            let (proxy, root) = (proxy.clone(), opening.root);
            move || proxy.send(Wake::Redraw(root))
        });
        let has_custom_title_bar = opening.shape.has_custom_title_bar;
        // The last app may not have started.
        title_bar::show(&*parts.window, !has_custom_title_bar);
        let surroundings = surroundings(&*parts.window, has_custom_title_bar, parts.is_focused);
        surroundings.apply(&*parts.window);
        parts.window.request_redraw();
        let window = Self {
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
            has_custom_title_bar,
            title_bar_press: TitleBarPress::default(),
            title_bar: DefaultTitleBar::new(opening.buttons),
            surroundings,
            // The app opened the others, so only it can close them.
            closing: Closing::new(opening.root != ROOT_TAG),
            state: WindowState::default(),
            is_occluded: parts.is_occluded,
            is_focused: parts.is_focused,
            blink: Blink::default(),
            frames: Frames::default(),
            next_change: None,
            input_method: parts.input_method,
            reading: Workers::new("paste", 1),
            drag: None,
            menu: None,
            proxy,
            color_scheme: opening.color_scheme.unwrap_or(preferences.color_scheme),
            background: opening.background,
            window: parts.window,
        };
        surroundings.let_through(&*window.window, window.size());
        window
    }

    /// Takes the app out of it, to put another one in.
    pub fn into_parts(self, title: &str, preferences: &Preferences) -> WindowParts {
        let mut input_method = self.input_method;
        input_method.set_field(&*self.window, None, None);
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
        let size = self.window.surface_size();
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
        self.update_surroundings();
        // The app has none to move or close the window with.
        title_bar::show(&*self.window, true);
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

    pub fn paste(&mut self, place: Place, paste: &Paste) {
        let field = match place {
            // It may have lost the focus since it was asked for.
            Place::Field(tag) => self.tree.focused_text().filter(|focused| *focused == tag),
            Place::Point(position) => self.tree.focus_field_at(position),
        };
        self.report_text();
        if let Some(tag) = field.filter(|tag| self.tree.paste_types(*tag).is_some()) {
            self.runtime.pasted(tag, paste);
        } else {
            for file in &paste.files {
                self.runtime.blobs().remove(&file.blob_id);
            }
        }
        if let Some(tag) = field.filter(|_| !paste.text.is_empty()) {
            self.tree.paste_into_field(tag, &paste.text);
            self.report_text();
        }
    }

    pub fn set_reduced_motion(&mut self, is_reduced: bool) {
        self.tree.reduces_motion = is_reduced;
    }

    /// `chosen` is the app's choice, if it doesn't follow the system.
    pub fn set_color_scheme(&mut self, system: ColorScheme, chosen: Option<ColorScheme>) {
        self.color_scheme = chosen.unwrap_or(system);
        self.window.set_theme(appearance::theme(system, chosen));
        self.window.request_redraw();
    }

    pub fn set_buttons(&mut self, buttons: Buttons) {
        self.title_bar.set_buttons(buttons);
        self.window.request_redraw();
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
            WindowRequest::PressTitleBar => self.press_title_bar(),
            WindowRequest::ShowMenu => self.show_window_menu(),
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
        self.accessibility.handle(&*self.window, event);
    }

    /// Whether an event is a press that lets JavaScript go on, as the app can't hear of it.
    pub fn resumes(&self, event: &WindowEvent) -> bool {
        self.paused.is_some()
            && match event {
                WindowEvent::PointerButton {
                    state: ElementState::Pressed,
                    button,
                    ..
                } => matches!(button, ButtonSource::Touch { .. }) || !self.is_on_title_bar(),
                _ => false,
            }
    }

    /// Does what the user wants with an event that's only about the window.
    pub fn handle(&mut self, event: WindowEvent, font_scale: f32) {
        match event {
            WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } => {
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
            WindowEvent::PointerButton {
                state,
                position,
                button: ButtonSource::Touch { finger_id, .. },
                ..
            } => {
                let phase = match state {
                    ElementState::Pressed => TouchPhase::Started,
                    ElementState::Released => TouchPhase::Ended,
                };
                self.handle_finger(finger_id, phase, self.position(position));
            }
            WindowEvent::PointerMoved {
                position,
                source: PointerSource::Touch { finger_id, .. },
                ..
            } => self.handle_finger(finger_id, TouchPhase::Moved, self.position(position)),
            // It's there once it presses.
            WindowEvent::PointerEntered {
                kind: PointerKind::Touch(_),
                ..
            } => {}
            // It does so after it was lifted too, when there's nothing left to cancel.
            WindowEvent::PointerLeft {
                kind: PointerKind::Touch(finger_id),
                ..
            } => self.cancel_finger(finger_id),
            // Pens are like the mouse.
            WindowEvent::PointerEntered { position, .. }
            | WindowEvent::PointerMoved { position, .. } => {
                self.mouse_moved(self.position(position));
            }
            WindowEvent::PointerLeft { .. } => self.mouse_left(),
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.pointer.set_modifiers(Modifiers {
                    ctrl: state.control_key(),
                    shift: state.shift_key(),
                    alt: state.alt_key(),
                    meta: state.meta_key(),
                });
                // What's under it can look different then, like a link.
                if let Some(position) = self.pointer.position()
                    && self.menu.is_none()
                {
                    self.move_over_input(Some(position));
                    self.pointer.follow_views(&self.tree, &self.runtime);
                    self.pointer.update_cursor(&*self.window);
                }
            }
            // The app can't hear of it now.
            WindowEvent::PointerButton { .. }
                if self.paused.is_some() && !self.is_on_title_bar() => {}
            WindowEvent::PointerButton { state, button, .. } => {
                match (button.mouse_button(), state) {
                    (Some(button), ElementState::Pressed) => self.press_mouse(button),
                    (Some(button), ElementState::Released) => self.release_mouse(button),
                    (None, _) => {}
                }
            }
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
                self.tree.set_active(is_focused);
                if is_focused {
                    thinpane_native::internal::set_window(&self.window, self.window.clone());
                }
                self.update_surroundings();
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
        let (position, modifiers) = (self.pointer.place_last(), self.input_modifiers());
        self.tree.cancel_input_mouse(position, modifiers);
        self.pointer.cancel(&self.tree, &self.runtime);
        self.cancel_fingers();
        self.title_bar.cancel();
        self.shortcut_keys.clear();
    }

    pub fn resize(&mut self, font_scale: f32) {
        self.close_menu();
        self.frames.forget();
        self.report_state();
        self.report_metrics(font_scale);
        self.surroundings.let_through(&*self.window, self.size());
        self.find_frame();
        self.window.request_redraw();
    }

    /// There's no event for another screen, so it's also called when the window may have
    /// moved to one.
    pub fn report_metrics(&mut self, font_scale: f32) {
        let direction = self.metrics.direction;
        let metrics = metrics(&*self.window, self.size(), font_scale, direction);
        // A minimized window on Windows has no size. The app keeps its layout.
        if metrics != self.metrics && metrics.width > 0.0 && metrics.height > 0.0 {
            self.metrics = metrics;
            self.runtime.resize(self.root(), metrics);
        }
    }

    pub fn report_state(&mut self) {
        let is_full_screen = self.window.fullscreen().is_some();
        let state = WindowState {
            is_maximized: self.window.is_maximized(),
            is_full_screen,
            title_bar_inset: title_bar::inset(self.has_custom_title_bar, is_full_screen),
        };
        if state != self.state {
            self.state = state;
            self.runtime.set_window_state(self.root(), state);
        }
        self.update_surroundings();
    }

    /// Has to be called when what they depend on may have changed.
    fn update_surroundings(&mut self) {
        let has_custom_title_bar = self.has_custom_title_bar && self.problem.is_none();
        let surroundings = surroundings(&*self.window, has_custom_title_bar, self.is_focused);
        if surroundings != self.surroundings {
            self.surroundings = surroundings;
            surroundings.apply(&*self.window);
            surroundings.let_through(&*self.window, self.size());
            self.frames.forget();
            self.window.request_redraw();
        }
    }

    /// Whether the system draws the title bar, and what else is around the app.
    fn has_system_frame(&self) -> bool {
        if MAY_DRAW_FRAME {
            self.window.is_decorated()
        } else {
            !self.has_custom_title_bar || self.problem.is_some()
        }
    }

    /// The app's, in logical pixels.
    fn size(&self) -> Size {
        let scale = self.window.scale_factor();
        self.surroundings
            .app_size(self.window.surface_size(), scale)
    }

    /// Where something is in the app, from where it is in its surface.
    fn position(&self, physical: PhysicalPosition<f64>) -> Point {
        let scale = self.window.scale_factor();
        let position = Vec2::new(physical.x, physical.y);
        ((position - self.surroundings.physical_origin(scale)) / scale).to_point()
    }

    /// `runs_app` is whether animations and what else waits for a frame run with those of
    /// this window.
    pub fn draw(&mut self, images: &mut ImageLoader, runs_app: bool) {
        let physical = self.window.surface_size();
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
        let is_scrolling = self.scroll_selection(now);
        self.report_scrolling();
        // What animations changed and what follows the scrolling.
        self.tree.apply(self.runtime.take_transaction(self.root()));
        if let Some((list, rows)) = self.tree.take_unmounted_rows() {
            self.runtime.rows_unmounted(list, &rows);
        }
        let is_moving = self.tree.move_modals(now) || is_gliding || is_scrolling;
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
            let area = area + self.surroundings.origin();
            self.input_method.set_area(&*self.window, area);
        }
        let cursor = self.tree.cursor().filter(|_| self.is_focused);
        let shows_cursor = self.blink.update(cursor, now);
        self.tree.show_cursor(shows_cursor);
        if self.menu.is_none() && !self.tree.is_dragging_scrollbar() {
            self.pointer.follow_views(&self.tree, &self.runtime);
            self.pointer.update_cursor(&*self.window);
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
        let size = self.size();
        self.update_default_title_bar();
        let surroundings = MAY_DRAW_FRAME.then_some(self.surroundings);
        let title_bar = &self.title_bar;
        let background = appearance::background(self.background, self.color_scheme);
        let around = (surroundings, title_bar, background);
        if let Some(problem) = &self.problem {
            self.window.pre_present_notify();
            let text = self.runtime.text();
            let font_scale = self.metrics.font_scale;
            self.renderer.render(|scene| {
                draw_window(around, scene, size, scale, |scene, at| {
                    problem::draw(problem, text, scene, size, at, scale, font_scale);
                });
            });
            return;
        }
        let (tree, menu, paused) = (&self.tree, self.menu.as_ref(), self.paused.as_ref());
        // While the window is hidden, one that waits to be shown stops the next.
        if is_compared && !is_moving && !self.is_occluded {
            let mut scene = Scene::default();
            draw_window(around, &mut scene, size, scale, |scene, at| {
                draw_app(tree, menu, paused, scene, size, at)
            });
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
        self.renderer.render(|scene| {
            draw_window(around, scene, size, scale, |scene, at| {
                draw_app(tree, menu, paused, scene, size, at);
            });
        });
        if is_moving || self.tree.wants_images() {
            self.window.request_redraw();
        }
    }

    /// How long the screen shows each frame.
    fn frame_interval(&self) -> Duration {
        let monitor = self.window.current_monitor();
        let rate =
            monitor.and_then(|monitor| monitor.current_video_mode()?.refresh_rate_millihertz());
        let rate = rate.map_or(60_000, NonZero::get);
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
        // The app starts below our title bar.
        let size = self.size();
        let title_bar = self.surroundings.title_bar();
        let area = Rect::new(0.0, -title_bar, size.width, size.height);
        let root = self.root();
        let order = || self.runtime.reading_order(root);
        self.accessibility.update(
            &mut self.tree,
            order,
            self.menu.as_ref(),
            &self.title,
            area,
            scale,
        );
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

/// Whether what's around the app can be up to us. The app's window may still have a frame of the
/// system.
const MAY_DRAW_FRAME: bool = cfg!(target_os = "linux");

/// Draws what's around and behind the app, and the app with `draw`. `size` is the app's.
fn draw_window<S: PaintScene>(
    (surroundings, title_bar, background): (Option<Surroundings>, &DefaultTitleBar, Color),
    scene: &mut S,
    size: Size,
    scale: f64,
    draw: impl FnOnce(&mut S, Affine),
) {
    let Some(surroundings) = surroundings else {
        let transform = Affine::scale(scale);
        let (area, smooth) = (size.to_rect(), AntiAliasing::Enabled);
        scene.fill(Fill::NonZero, transform, background, None, &area, smooth);
        draw(scene, transform);
        return;
    };
    let origin = surroundings.physical_origin(scale);
    let transform = Affine::translate(origin) * Affine::scale(scale);
    surroundings.draw(scene, size, transform, background, |scene| {
        if surroundings.title_bar() == 0.0 {
            draw(scene, transform);
            return;
        }
        // The app can't draw over it.
        scene.push_clip_layer(Fill::NonZero, transform, &size.to_rect());
        draw(scene, transform);
        scene.pop_layer();
        title_bar.draw(scene, transform);
    });
}

fn draw_app(
    tree: &ViewTree,
    menu: Option<&Menu>,
    paused: Option<&Paused>,
    scene: &mut impl PaintScene,
    size: Size,
    transform: Affine,
) {
    tree.draw(scene, size, transform);
    if let Some(menu) = menu {
        menu.draw(scene, transform);
    }
    if let Some(paused) = paused {
        paused.draw(scene, size, transform);
    }
}

/// What should be around the app, as far as that's up to us.
fn surroundings(window: &dyn Window, has_custom_title_bar: bool, is_focused: bool) -> Surroundings {
    if !MAY_DRAW_FRAME || window.is_decorated() || window.fullscreen().is_some() {
        return Surroundings::default();
    }
    let surroundings = if window.is_maximized() {
        Surroundings::default()
    } else {
        Surroundings::of(window, is_focused)
    };
    if has_custom_title_bar {
        surroundings
    } else {
        surroundings.with_title_bar()
    }
}

/// How large an app is that hasn't been put in its window yet, in logical pixels.
pub fn size(window: &dyn Window, has_custom_title_bar: bool) -> Size {
    let surroundings = surroundings(window, has_custom_title_bar, false);
    surroundings.app_size(window.surface_size(), window.scale_factor())
}

/// `size` is the app's, in logical pixels.
pub fn metrics(
    window: &dyn Window,
    size: Size,
    font_scale: f32,
    direction: LayoutDirection,
) -> WindowMetrics {
    let scale = window.scale_factor();
    let size = LogicalSize::new(size.width as f32, size.height as f32);
    // Wayland only tells which one it is once the window is shown.
    let screen = window
        .current_monitor()
        .or_else(|| window.available_monitors().next())
        .and_then(|monitor| monitor.current_video_mode())
        .map_or(size, |mode| mode.size().to_logical(scale));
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
