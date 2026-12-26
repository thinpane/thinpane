mod closing;
mod editing;
mod fingers;
mod keyboard;
mod menu;
mod pull;

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use accesskit::ActionRequest;
use anyrender::{PaintScene, WindowRenderer, recording::Scene};
use anyrender_skia::SkiaWindowRenderer;
use cache::Cache;
use kurbo::{Affine, Point, Size, Vec2};
use network::Client;
use runtime::{
    ClipboardRequest, ColorScheme, Debugger, ImageRequest, LayoutDirection, Modifiers, Offset,
    Preferences, Runtime, ScrollPhase, WindowMetrics, WindowRequest, WindowState,
};
use text::{FontFile, Unit};
use url::Url;
#[cfg(target_os = "linux")]
use winit::platform::wayland::{ActiveEventLoopExtWayland, WindowAttributesExtWayland};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    error::EventLoopError,
    event::{ElementState, MouseButton, MouseScrollDelta, StartCause, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::PhysicalKey,
    window::{Fullscreen, Window, WindowId},
};

use closing::{Answer, Closing};
use pull::Pull;

use crate::{
    App,
    accessibility::Accessibility,
    appearance,
    blink::Blink,
    clipboard::{Board, Clipboard},
    delegate::{HostDelegate, Place, Wake},
    development::DevServer,
    direction,
    downloads::Progress,
    fingers::Fingers,
    frames::Frames,
    image::ImageEvent,
    image_loader::{Change, Failure, ImageLoader},
    input::Pointer,
    input_method::InputMethod,
    menu::Menu,
    paused::Paused,
    problem,
    shortcuts::Shortcuts,
    swipe::Swipe,
    text_size,
    tree::{Request, Throw, ViewTree},
    words,
};

/// How far an arrow key scrolls, in logical pixels.
const SCROLL_STEP: f64 = 50.0;

/// How far one click of a mouse wheel does. On Windows, that's as in Chromium.
const WHEEL_STEP: f64 = if cfg!(windows) { 100.0 } else { 50.0 };

/// How much space images from the web can take on disk.
const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;

/// Without a script, it comes from Metro at the URL.
pub fn run(
    app: &App,
    fonts: &[FontFile],
    url: &Url,
    script: Option<Vec<u8>>,
) -> Result<(), EventLoopError> {
    // The event loop sleeps until there's an event, and a frame is drawn only
    // when one was requested.
    let event_loop = EventLoop::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    // Both are asked for at the same time.
    let font_scale = text_size::follow(proxy.clone());
    let (preferences, _subscription) = appearance::follow_preferences(proxy.clone());
    let server = script.is_none().then(|| {
        let mut server = DevServer::new(url.clone(), proxy.clone());
        server.load();
        server
    });
    // Release builds leave out what it needs.
    let debugger = server
        .as_ref()
        .filter(|_| cfg!(debug_assertions))
        .map(|server| server.debugger(app));
    event_loop.run_app(&mut Host {
        app,
        fonts,
        script,
        url,
        server,
        debugger,
        proxy,
        preferences,
        font_scale: font_scale(),
        open: None,
    })
}

struct Host<'a> {
    app: &'a App<'a>,
    fonts: &'a [FontFile],
    /// In development mode it's sent by Metro instead, and then the window opens.
    script: Option<Vec<u8>>,
    url: &'a Url,
    /// In development mode.
    server: Option<DevServer>,
    /// In development mode, and only in debug builds.
    debugger: Option<Debugger>,
    proxy: EventLoopProxy<Wake>,
    preferences: Preferences,
    /// How much larger than usual the user wants text.
    font_scale: f32,
    open: Option<OpenWindow>,
}

struct OpenWindow {
    /// Without a script while there's a problem.
    runtime: Runtime,
    /// Why the script failed, once it has.
    failure: Arc<OnceLock<String>>,
    /// Why there's no app, which the window shows then.
    problem: Option<String>,
    /// While JavaScript is stopped at a breakpoint.
    paused: Option<Paused>,
    metrics: WindowMetrics,
    tree: ViewTree,
    images: ImageLoader,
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
    input_method: InputMethod,
    clipboard: Clipboard,
    /// While it's open, the mouse and the keyboard are only for it.
    menu: Option<Menu>,
    proxy: EventLoopProxy<Wake>,
    /// What the user has chosen in the system.
    system_color_scheme: ColorScheme,
    /// The app's choice, if it doesn't follow the system.
    color_scheme: Option<ColorScheme>,
    window: Arc<Window>,
}

struct StartedApp {
    runtime: Runtime,
    metrics: WindowMetrics,
    images: ImageLoader,
    shortcuts: Arc<Mutex<Shortcuts>>,
    failure: Arc<OnceLock<String>>,
}

impl Host<'_> {
    /// Without a script, there's a window but no app.
    fn open(&self, event_loop: &ActiveEventLoop, script: Option<&[u8]>) -> OpenWindow {
        let app = self.app;
        let attributes = Window::default_attributes()
            .with_title(app.title)
            .with_inner_size(LogicalSize::new(app.width, app.height))
            .with_min_inner_size(LogicalSize::new(app.min_width, app.min_height))
            .with_theme(appearance::theme(self.preferences.color_scheme, None))
            // Assistive tools have to know of it before it's shown.
            .with_visible(false);
        // How the desktop finds the app's name and icon. It's the same for X11.
        #[cfg(target_os = "linux")]
        let attributes = WindowAttributesExtWayland::with_name(attributes, app.id, app.id);
        let window = event_loop
            .create_window(attributes)
            .expect("failed to create a window");
        let accessibility = Accessibility::new(event_loop, &window, self.proxy.clone());
        window.set_visible(true);
        let window = Arc::new(window);

        // The app starts on its own thread while the renderer does on this one.
        let app = self.start_app(script, &window);

        let size = window.inner_size();
        let mut renderer = SkiaWindowRenderer::new();
        // On desktop this finishes before returning.
        renderer.resume(window.clone(), size.width, size.height, || {});
        assert!(renderer.complete_resume(), "the renderer didn't start");
        window.request_redraw();
        OpenWindow {
            runtime: app.runtime,
            failure: app.failure,
            problem: None,
            paused: None,
            metrics: app.metrics,
            tree: self.tree(),
            images: app.images,
            pointer: Pointer::default(),
            fingers: Fingers::default(),
            shortcuts: app.shortcuts,
            shortcut_keys: HashSet::new(),
            swipe: None,
            swipe_start: None,
            pull: None,
            renderer,
            accessibility,
            title: self.app.title.to_owned(),
            closing: Closing::default(),
            state: WindowState::default(),
            is_occluded: false,
            is_focused: false,
            blink: Blink::default(),
            frames: Frames::default(),
            input_method: InputMethod::default(),
            clipboard: Clipboard::new(event_loop.owned_display_handle()),
            menu: None,
            proxy: self.proxy.clone(),
            system_color_scheme: self.preferences.color_scheme,
            color_scheme: None,
            window,
        }
    }

    /// Starts the app again in its window, with another script.
    fn reload(&self, open: OpenWindow, script: Option<&[u8]>) -> OpenWindow {
        let OpenWindow {
            runtime,
            images,
            pointer,
            shortcut_keys,
            renderer,
            accessibility,
            is_occluded,
            is_focused,
            mut input_method,
            clipboard,
            proxy,
            window,
            ..
        } = open;
        // This ends the old app.
        drop((runtime, images));
        input_method.set_field(&window, None, None);
        window.set_title(self.app.title);
        window.set_theme(appearance::theme(self.preferences.color_scheme, None));

        let app = self.start_app(script, &window);
        let mut open = OpenWindow {
            runtime: app.runtime,
            failure: app.failure,
            problem: None,
            paused: None,
            metrics: app.metrics,
            tree: self.tree(),
            images: app.images,
            pointer: pointer.for_new_app(),
            fingers: Fingers::default(),
            shortcuts: app.shortcuts,
            shortcut_keys,
            swipe: None,
            swipe_start: None,
            pull: None,
            renderer,
            accessibility,
            title: self.app.title.to_owned(),
            closing: Closing::default(),
            state: WindowState::default(),
            is_occluded,
            is_focused,
            blink: Blink::default(),
            frames: Frames::default(),
            input_method,
            clipboard,
            menu: None,
            proxy,
            system_color_scheme: self.preferences.color_scheme,
            color_scheme: None,
            window,
        };
        open.report_visibility();
        open.report_state();
        open.report_assistance();
        open.window.request_redraw();
        open
    }

    fn tree(&self) -> ViewTree {
        let mut tree = ViewTree::new();
        tree.reduces_motion = self.preferences.reduced_motion;
        tree
    }

    fn start_app(&self, script: Option<&[u8]>, window: &Window) -> StartedApp {
        let (direction, i18n_manager) = direction::start(self.app.id);
        let metrics = metrics(window, self.font_scale, direction);
        let client = Arc::new(Client::default());
        let shortcuts = Arc::default();
        let failure = Arc::default();
        let delegate = HostDelegate {
            proxy: self.proxy.clone(),
            sources: self.server.as_ref().map(DevServer::sources),
            shortcuts: Arc::clone(&shortcuts),
            failure: Arc::clone(&failure),
        };
        let modules = self.app.modules.iter().map(|make| make());
        let runtime = Runtime::new(
            delegate,
            client.clone(),
            self.fonts,
            metrics,
            self.preferences,
            [i18n_manager, words::module()]
                .into_iter()
                .chain(modules)
                .collect(),
            self.debugger.as_ref(),
        );
        if let Some(script) = script {
            runtime.load_script(script, self.url.as_str());
            if self.server.is_some() {
                runtime.start_fast_refresh(self.url);
            }
            runtime.start_app(self.app.component);
        }

        let proxy = self.proxy.clone();
        let blobs = runtime.blobs().clone();
        // Without a place for it, everything is downloaded each time.
        let cache = dirs::cache_dir().map(|folder| {
            let folder = folder.join(self.app.id).join("images");
            Cache::new(folder, MAX_CACHE_BYTES)
        });
        let images = ImageLoader::new(client, blobs, cache, move |change| {
            let wake = match change {
                Change::Progress => Wake::ImageProgress,
                Change::Done => Wake::Frame,
            };
            // It fails only once the event loop is gone, when nothing is shown.
            let _ = proxy.send_event(wake);
        });
        StartedApp {
            runtime,
            metrics,
            images,
            shortcuts,
            failure,
        }
    }

    /// Shows why there's no app, until there's a script again.
    fn show_problem(&mut self, event_loop: &ActiveEventLoop, problem: String) {
        self.show(event_loop, None).problem = Some(problem);
        if let Some(server) = &mut self.server {
            server.retry();
        }
    }

    /// Shows the app in its window, which may have to open first.
    fn show(&mut self, event_loop: &ActiveEventLoop, script: Option<&[u8]>) -> &mut OpenWindow {
        let open = match self.open.take() {
            Some(open) => self.reload(open, script),
            None => self.open(event_loop, script),
        };
        self.open.insert(open)
    }
}

impl OpenWindow {
    fn resize(&mut self, font_scale: f32) {
        self.close_menu();
        self.frames.forget();
        self.report_metrics(font_scale);
        self.report_visibility();
        self.report_state();
        self.window.request_redraw();
    }

    /// There's no event for another screen, so it's also called when the window may have
    /// moved to one.
    fn report_metrics(&mut self, font_scale: f32) {
        let metrics = metrics(&self.window, font_scale, self.metrics.direction);
        // A minimized window on Windows has no size. The app keeps its layout.
        if metrics != self.metrics && metrics.width > 0.0 && metrics.height > 0.0 {
            self.metrics = metrics;
            self.runtime.resize(metrics);
        }
    }

    fn report_state(&mut self) {
        let state = WindowState {
            is_maximized: self.window.is_maximized(),
            is_full_screen: self.window.fullscreen().is_some(),
        };
        if state != self.state {
            self.state = state;
            self.runtime.set_window_state(state);
        }
    }

    fn report_visibility(&self) {
        let size = self.window.inner_size();
        let is_minimized = size.width == 0 || size.height == 0;
        self.runtime.set_visible(!self.is_occluded && !is_minimized);
    }

    fn draw(&mut self) {
        let physical = self.window.inner_size();
        if physical.width == 0 || physical.height == 0 {
            return;
        }
        let is_compared = self.frames.start();
        self.runtime.start_frame();
        self.tree.set_assisted(self.accessibility.is_used());
        // Changes wait for the next frame, so that several can share it.
        self.tree.apply(self.runtime.take_transaction());
        self.runtime.run_animations();
        let now = Instant::now();
        let is_gliding = self.tree.move_glides(now);
        if is_gliding {
            // What's under a mouse that selects is another text now.
            self.drag_text();
        }
        self.report_scrolling();
        // What animations changed and what follows the scrolling.
        self.tree.apply(self.runtime.take_transaction());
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
        for (tag, event) in self.tree.load_images(&mut self.images, scale) {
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
                return;
            }
        } else {
            self.frames.forget();
        }
        self.window.pre_present_notify();
        let (tree, menu, paused) = (&self.tree, self.menu.as_ref(), self.paused.as_ref());
        self.renderer
            .render(|scene| draw_window(tree, menu, paused, scene, size, scale));
        if is_moving {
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

    /// Tells the app whether there are assistive tools.
    fn report_assistance(&self) {
        self.runtime.set_assisted(self.accessibility.is_used());
    }

    fn assist(&mut self, request: &ActionRequest) {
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

    fn update_accessibility(&mut self) {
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

    fn move_mouse(&mut self, position: Point) {
        self.pointer.move_to(position, &self.tree, &self.runtime);
        self.pointer.update_cursor(&self.window);
        self.touch_scrollbars();
    }

    /// Has to be called when the mouse moved.
    fn touch_scrollbars(&mut self) {
        let target = self.pointer.target();
        let is_new = self.tree.touch_scrollbars(target, Instant::now());
        if self.tree.hover_scrollbar(target, self.pointer.position()) || is_new {
            self.window.request_redraw();
        }
    }

    /// Returns whether the mouse button is for a scrollbar.
    fn press_on_scrollbar(&mut self, button: MouseButton) -> bool {
        // The others wait until it's let go.
        if self.tree.is_dragging_scrollbar() {
            return true;
        }
        let is_pressed = button == MouseButton::Left
            && self
                .pointer
                .position()
                .is_some_and(|position| self.tree.press_scrollbar(position));
        if is_pressed {
            self.window.request_redraw();
        }
        is_pressed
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
            ImageEvent::Loaded(size) => self.runtime.image_loaded(tag, *size),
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

fn metrics(window: &Window, font_scale: f32, direction: LayoutDirection) -> WindowMetrics {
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

impl ApplicationHandler<Wake> for Host<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_none()
            && let Some(script) = &self.script
        {
            self.open = Some(self.open(event_loop, Some(script)));
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, wake: Wake) {
        // The window may not be open yet.
        match wake {
            Wake::Preferences(preferences) => self.preferences = preferences,
            Wake::TextSize(font_scale) => self.font_scale = font_scale,
            _ => {}
        }
        match (wake, &mut self.open) {
            (Wake::Reload, _) => {
                if let Some(server) = &mut self.server {
                    server.load();
                }
            }
            (Wake::Script(script), _) => {
                self.show(event_loop, Some(&script));
            }
            (Wake::NoScript(problem), _) => self.show_problem(event_loop, problem),
            (Wake::Edited, open) => {
                if let Some(server) = &mut self.server {
                    server.edited();
                    // Otherwise the app updates itself.
                    if open.as_ref().is_some_and(|open| open.problem.is_some()) {
                        server.retry();
                    }
                }
            }
            (_, None) => {}
            (Wake::Failed, Some(open)) => {
                // It may have been the last app's.
                if let Some(problem) = open.failure.get().cloned() {
                    self.show_problem(event_loop, problem);
                }
            }
            (Wake::Paused(is_paused), Some(open)) => {
                let text = open.runtime.text();
                let scale = open.window.scale_factor();
                open.paused = is_paused.then(|| Paused::new(text, self.font_scale, scale));
                open.window.request_redraw();
            }
            (Wake::Errors, Some(open)) => {
                // Those are the last app's then.
                if open.problem.is_none() {
                    open.runtime.start_errors();
                }
            }
            (Wake::Frame, Some(open)) => {
                if open.frames.request(Instant::now()) {
                    open.window.request_redraw();
                }
            }
            // Nothing looks different, so it doesn't take a frame.
            (Wake::ImageProgress, Some(open)) => {
                for (tag, event) in open.tree.image_progress() {
                    open.report_image(tag, &event);
                }
            }
            (Wake::Image(ImageRequest::Size(source, promise)), Some(open)) => {
                open.images
                    .measure(source, move |size| promise.settle(size));
            }
            (Wake::Image(ImageRequest::Prefetch(source, promise)), Some(open)) => {
                open.images
                    .prefetch(source, move |is_kept| promise.settle(is_kept));
            }
            (Wake::Image(ImageRequest::Query(uris, promise)), Some(open)) => {
                open.images
                    .query(uris, move |images| promise.resolve(images));
            }
            (Wake::Accessibility, Some(open)) => {
                open.update_accessibility();
                open.report_assistance();
            }
            (Wake::Announcement { text, is_urgent }, Some(open)) => {
                if open.accessibility.announce(&text, is_urgent) {
                    open.update_accessibility();
                }
            }
            (Wake::Assist(request), Some(open)) => open.assist(&request),
            (Wake::Clipboard(ClipboardRequest::Write(text)), Some(open)) => {
                open.clipboard.write(Board::Clipboard, text);
            }
            (Wake::Clipboard(ClipboardRequest::Read(promise)), Some(open)) => {
                let answer = move |text: String| promise.resolve(&text);
                open.clipboard.read(Board::Clipboard, answer);
            }
            (Wake::Paste(place, text), Some(open)) => {
                match place {
                    Place::Field(tag) => open.tree.paste_into_field(tag, &text),
                    Place::Point(position) => open.tree.paste_at(position, &text),
                }
                open.report_text();
            }
            (Wake::Preferences(preferences), Some(open)) => {
                open.runtime.set_preferences(preferences);
                open.tree.reduces_motion = preferences.reduced_motion;
                open.system_color_scheme = preferences.color_scheme;
                let theme = appearance::theme(preferences.color_scheme, open.color_scheme);
                open.window.set_theme(theme);
            }
            (Wake::Window(request), Some(open)) => match request {
                WindowRequest::SetTitle(title) => {
                    open.title = title.unwrap_or_else(|| self.app.title.to_owned());
                    open.window.set_title(&open.title);
                    open.update_accessibility();
                }
                WindowRequest::AskBeforeClosing(asks) => open.closing.asks = asks,
                WindowRequest::Asked => open.closing.answered(),
                WindowRequest::Close => event_loop.exit(),
                WindowRequest::Minimize => open.window.set_minimized(true),
                WindowRequest::Maximize(is_maximized) => open.window.set_maximized(is_maximized),
                WindowRequest::FullScreen(is_full_screen) => {
                    // On the screen it's on.
                    let full_screen = is_full_screen.then_some(Fullscreen::Borderless(None));
                    open.window.set_fullscreen(full_screen);
                }
            },
            (Wake::TextSize(font_scale), Some(open)) => open.resize(font_scale),
            (Wake::ColorSchemeChosen(color_scheme), Some(open)) => {
                open.color_scheme = color_scheme;
                let theme = appearance::theme(self.preferences.color_scheme, color_scheme);
                open.window.set_theme(theme);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.accessibility.handle(&open.window, &event);
        match event {
            WindowEvent::CloseRequested => match open.closing.request(Instant::now()) {
                Answer::Close => event_loop.exit(),
                Answer::AskApp => open.runtime.ask_to_close(),
                Answer::Wait => {}
            },
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                open.resize(self.font_scale)
            }
            WindowEvent::Moved(_) => open.report_metrics(self.font_scale),
            // Frames aren't drawn while the window is hidden, so one is needed
            // when it shows again.
            WindowEvent::Occluded(is_occluded) => {
                open.is_occluded = is_occluded;
                open.report_visibility();
                if !is_occluded {
                    open.frames.forget();
                    open.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                // Its size may be the same as before, and then this is all that Wayland
                // causes. It doesn't say when the window moves either. It's not for X11,
                // where the server has to be asked.
                #[cfg(target_os = "linux")]
                if event_loop.is_wayland() {
                    open.report_state();
                    open.report_metrics(self.font_scale);
                }
                open.draw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position: LogicalPosition<f64> =
                    position.to_logical(open.window.scale_factor());
                let position = Point::new(position.x, position.y);
                if let Some(menu) = &mut open.menu {
                    if menu.move_mouse(Some(position)) {
                        open.window.request_redraw();
                    }
                    return;
                }
                if open.tree.drag_scrollbar(position) {
                    open.window.request_redraw();
                    return;
                }
                open.move_mouse(position);
                open.drag_text();
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some(menu) = &mut open.menu
                    && menu.move_mouse(None)
                {
                    open.window.request_redraw();
                }
                open.cancel_pull();
                open.pointer.leave(&open.tree, &open.runtime);
                open.touch_scrollbars();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                open.pointer.set_modifiers(Modifiers {
                    ctrl: state.control_key(),
                    shift: state.shift_key(),
                    alt: state.alt_key(),
                    meta: state.super_key(),
                });
            }
            // The app can't hear of it now.
            WindowEvent::MouseInput { state, .. } if open.paused.is_some() => {
                if state == ElementState::Pressed
                    && let Some(debugger) = &self.debugger
                {
                    debugger.resume();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed
                    && let Some(position) = open.pointer.position()
                {
                    open.tree.catch(position);
                }
                // JavaScript looks up where the pressed view is.
                open.report_scrolling();
                match state {
                    ElementState::Pressed => {
                        if open.press_on_menu(button) || open.press_on_scrollbar(button) {
                            return;
                        }
                        open.pointer.press(button, &open.tree, &open.runtime);
                        if button == MouseButton::Left {
                            open.press_text();
                        }
                        if button == MouseButton::Middle
                            && cfg!(target_os = "linux")
                            && let Some(position) = open.pointer.position()
                        {
                            open.paste(Board::Selection, Place::Point(position));
                        }
                        if button == MouseButton::Right
                            && let Some(position) = open.pointer.position()
                            && open.tree.press_for_menu(position, Unit::Character)
                        {
                            open.open_menu(position);
                        }
                    }
                    ElementState::Released => {
                        if button == MouseButton::Left
                            && let Some(position) = open.tree.release_scrollbar()
                        {
                            open.move_mouse(position);
                            return;
                        }
                        if button == MouseButton::Left
                            && let Some(pressed) = open.pointer.pressed()
                            && (open.tree.focused_field() == Some(pressed.tag)
                                || open.tree.is_selecting(pressed.tag))
                        {
                            open.share_selection();
                        }
                        open.pointer.release(button, &open.tree, &open.runtime);
                        if button == MouseButton::Left {
                            open.release_on_menu();
                        }
                    }
                }
            }
            WindowEvent::Touch(touch) => match &self.debugger {
                // The app can't hear of it now.
                Some(debugger) if open.paused.is_some() && touch.phase == TouchPhase::Started => {
                    debugger.resume();
                }
                _ => open.handle_finger(&touch),
            },
            WindowEvent::KeyboardInput {
                event,
                // Those only repeat what was already pressed.
                is_synthetic: false,
                ..
            } => match event.state {
                ElementState::Pressed => open.press_key(&event),
                ElementState::Released => open.release_key(&event),
            },
            WindowEvent::Ime(event) => open.handle_input_method(event),
            WindowEvent::MouseWheel { delta, phase, .. } => open.scroll(delta, phase),
            WindowEvent::Focused(is_focused) => {
                if !is_focused {
                    open.close_menu();
                    open.tree.release_scrollbar();
                    // The release may never come.
                    open.pointer.cancel(&open.tree, &open.runtime);
                    open.cancel_fingers();
                    open.shortcut_keys.clear();
                }
                open.runtime.set_focused(is_focused);
                open.is_focused = is_focused;
                open.report_metrics(self.font_scale);
                if open.tree.cursor().is_some() {
                    open.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(open)) = (cause, &self.open) {
            open.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(open) = &mut self.open {
            let now = Instant::now();
            open.check_held_finger(now);
            if open.tree.bars.take_due(now) {
                open.window.request_redraw();
            }
        }
        let next = self.open.as_ref().and_then(|open| {
            let blink = open.blink.next(Instant::now());
            let bars = open.tree.bars.next();
            blink
                .into_iter()
                .chain(open.frames.next())
                .chain(open.fingers.next_hold())
                .chain(bars)
                .min()
        });
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // The window has to go before the event loop it belongs to.
        self.open = None;
    }
}
