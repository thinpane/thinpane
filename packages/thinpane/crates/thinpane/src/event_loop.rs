//! Runs an app: starts it, and passes on what happens to it and its windows.

use std::{
    iter, mem,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

use bytes::Bytes;
use thinpane_cache::Cache;
use thinpane_native::Native;
use thinpane_network::Client;
use thinpane_runtime::{
    ColorScheme, Debugger, ImageRequest, Preferences, ROOT_TAG, Runtime, WindowRequest, WindowShape,
};
use thinpane_text::FontFile;
use url::Url;
use winit::{
    application::ApplicationHandler,
    error::EventLoopError,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

use crate::{
    App, TitleBar, appearance,
    clipboard::Clipboard,
    delegate::{HostDelegate, Proxy, Wake},
    details::Details,
    development::DevServer,
    direction,
    image_loader::{Change, ImageLoader},
    shortcuts::Shortcuts,
    system, text_size,
    window::{self, AppParts, OpenWindow, Opening, WindowParts},
    window_buttons::{self, Buttons, Reporter},
    words,
};

/// How much space images from the web can take on disk.
const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;

/// How long a window has to draw a frame, before the app runs with those of another. Hidden
/// ones may never do, and Wayland doesn't say which are.
const FRAME_PATIENCE: Duration = Duration::from_millis(100);

/// How long the app can go on without its windows, to finish what it does.
const END_PATIENCE: Duration = Duration::from_secs(5);

/// Without a script, it comes from Metro at the URL.
pub fn run(
    app: &App,
    details: &Details,
    fonts: &[FontFile],
    url: &Url,
    script: Option<Bytes>,
) -> Result<(), EventLoopError> {
    // The event loop sleeps until there's an event, and a frame is drawn only
    // when one was requested.
    let mut event_loop = EventLoop::new()?;
    let (proxy, wakes) = Proxy::new(event_loop.create_proxy());
    let clipboard_proxy = proxy.clone();
    thinpane_native::internal::clipboard::serve(move |request| {
        clipboard_proxy.send(Wake::Clipboard(request.into()));
    });
    // All are asked for at the same time.
    let font_scale = text_size::follow(proxy.clone());
    let buttons = window_buttons::follow(proxy.clone());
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
        .map(|server| server.debugger(details));
    // The windows in it have to go before the event loop they belong to.
    let mut host = Host {
        app,
        details,
        fonts,
        script,
        url,
        server,
        debugger,
        proxy,
        wakes,
        clipboard: Clipboard::default(),
        preferences,
        font_scale: font_scale(),
        buttons: buttons(),
        running: None,
        ending: None,
    };
    event_loop
        .run_on_demand_ext()
        .expect("desktops have it")
        .run_app_on_demand(&mut host)
}

struct Host<'a> {
    app: &'a App<'a>,
    details: &'a Details,
    fonts: &'a [FontFile],
    /// In development mode it's sent by Metro instead, and then the app starts.
    script: Option<Bytes>,
    url: &'a Url,
    /// In development mode.
    server: Option<DevServer>,
    /// In development mode, and only in debug builds.
    debugger: Option<Debugger>,
    proxy: Proxy,
    wakes: Receiver<Wake>,
    clipboard: Clipboard,
    preferences: Preferences,
    /// How much larger than usual the user wants text.
    font_scale: f32,
    /// Those that title bars have.
    buttons: Buttons,
    running: Option<RunningApp>,
    /// After that, once its main window has closed.
    ending: Option<EndingApp>,
}

/// An app without windows, which finishes what it does.
struct EndingApp {
    /// Stops when it's dropped.
    _runtime: Rc<Runtime>,
    /// When it ends even if it hasn't finished.
    deadline: Instant,
}

struct RunningApp {
    /// Why the script failed, once it has.
    failure: Arc<OnceLock<String>>,
    images: ImageLoader,
    buttons: Reporter,
    shortcuts: Arc<Mutex<Shortcuts>>,
    /// The app's choice, if it doesn't follow the system.
    color_scheme: Option<ColorScheme>,
    window_requests: Receiver<(i32, WindowRequest)>,
    /// Without a script while there's a problem.
    runtime: Rc<Runtime>,
    /// The app ends with it.
    main: OpenWindow,
    /// Those that the app opened itself.
    others: Vec<OpenWindow>,
    /// The root view of the window whose frames the app's animations run with.
    paced_by: i32,
    awaited: Awaited,
    known: Known,
}

/// A frame for the app's animations and what else waits for one.
enum Awaited {
    Nothing,
    /// From the window that the app is paced by, since then.
    Frame(Instant),
    /// From any window, which the app is paced by from then on.
    FrameOfAny,
}

/// What the app knows of all its windows together.
#[derive(Clone, Copy)]
struct Known {
    /// Whether any can be seen.
    is_visible: bool,
    /// Whether any has the keyboard.
    is_focused: bool,
    /// Whether there are assistive tools.
    is_assisted: bool,
}

struct StartedApp {
    failure: Arc<OnceLock<String>>,
    images: ImageLoader,
    buttons: Reporter,
    window_requests: Receiver<(i32, WindowRequest)>,
    parts: AppParts,
}

impl Host<'_> {
    /// Without a script, there's a window but no app.
    fn open(&self, event_loop: &dyn ActiveEventLoop, script: Option<Bytes>) -> RunningApp {
        let (window, accessibility) = window::create(
            event_loop,
            &self.details.id,
            &self.main_window(),
            &self.preferences,
            self.proxy.clone(),
        );
        // The app starts on its own thread while the renderer does on this one.
        let app = self.start_app(script, &*window);
        self.show_app(app, WindowParts::new(window, accessibility))
    }

    fn main_window(&self) -> Opening<'_> {
        let App {
            width,
            height,
            min_width,
            min_height,
            title_bar,
            background,
            ..
        } = *self.app;
        Opening {
            root: ROOT_TAG,
            title: &self.details.name,
            shape: WindowShape {
                width: width as f32,
                height: height as f32,
                min_width: min_width as f32,
                min_height: min_height as f32,
                has_custom_title_bar: title_bar == TitleBar::Custom,
            },
            color_scheme: None,
            background,
            buttons: self.buttons,
        }
    }

    /// Starts the app again in its main window, with another script.
    fn reload(&self, running: RunningApp, script: Option<Bytes>) -> RunningApp {
        let RunningApp {
            images,
            runtime,
            main,
            others,
            ..
        } = running;
        drop(others);
        let window = main.into_parts(&self.details.name, &self.preferences);
        // This ends the old app.
        drop((runtime, images));
        let app = self.start_app(script, window.window());
        let mut running = self.show_app(app, window);
        running.main.report_state();
        running
    }

    /// Puts an app that just started in its window.
    fn show_app(&self, app: StartedApp, window: WindowParts) -> RunningApp {
        let StartedApp {
            failure,
            images,
            buttons,
            window_requests,
            parts,
        } = app;
        RunningApp {
            failure,
            images,
            buttons,
            shortcuts: Arc::clone(&parts.shortcuts),
            color_scheme: None,
            window_requests,
            runtime: Rc::clone(&parts.runtime),
            main: OpenWindow::new(
                &self.main_window(),
                parts,
                window,
                &self.preferences,
                self.proxy.clone(),
            ),
            others: Vec::new(),
            paced_by: ROOT_TAG,
            awaited: Awaited::Nothing,
            // What it takes for granted when it starts.
            known: Known {
                is_visible: true,
                is_focused: false,
                is_assisted: false,
            },
        }
    }

    fn start_app(&self, script: Option<Bytes>, window: &dyn Window) -> StartedApp {
        let (direction, i18n_manager) = direction::start(&self.details.id);
        let size = window::size(window, self.app.title_bar == TitleBar::Custom);
        let metrics = window::metrics(window, size, self.font_scale, direction);
        let client = Arc::new(Client::default());
        let shortcuts = Arc::default();
        let failure = Arc::default();
        let (sender, window_requests) = channel();
        let delegate = HostDelegate {
            proxy: self.proxy.clone(),
            sources: self.server.as_ref().map(DevServer::sources),
            shortcuts: Arc::clone(&shortcuts),
            window_requests: sender,
            failure: Arc::clone(&failure),
        };
        let (buttons, buttons_module) = Reporter::new(self.buttons);
        let ours = Native {
            modules: vec![
                i18n_manager,
                words::module(),
                system::module(),
                buttons_module,
            ],
            ..Native::default()
        };
        let apps = self.app.native.iter().map(|make| make());
        let native = iter::once(ours).chain(apps).collect();
        let runtime = Runtime::new(
            delegate,
            client.clone(),
            self.fonts,
            metrics,
            self.preferences,
            native,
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
            let folder = folder.join(&self.details.id).join("images");
            Cache::new(folder, MAX_CACHE_BYTES)
        });
        let images = ImageLoader::new(client, blobs, cache, move |change| {
            let wake = match change {
                Change::Progress => Wake::ImageProgress,
                Change::Done => Wake::ImageDone,
            };
            proxy.send(wake);
        });
        StartedApp {
            failure,
            images,
            buttons,
            window_requests,
            parts: AppParts {
                runtime: Rc::new(runtime),
                shortcuts,
                metrics,
            },
        }
    }

    /// Shows why there's no app, until there's a script again.
    fn show_problem(&mut self, event_loop: &dyn ActiveEventLoop, problem: String) {
        self.show(event_loop, None).main.show_problem(problem);
        if let Some(server) = &mut self.server {
            server.retry();
        }
    }

    /// Shows the app in its main window, which may have to open first.
    fn show(&mut self, event_loop: &dyn ActiveEventLoop, script: Option<Bytes>) -> &mut RunningApp {
        let running = match self.running.take() {
            Some(running) => self.reload(running, script),
            None => self.open(event_loop, script),
        };
        self.running.insert(running)
    }

    /// Does what the app wants of its windows.
    fn handle_window_requests(&mut self, event_loop: &dyn ActiveEventLoop) {
        while let Some(app) = &mut self.running
            && let Ok((root, request)) = app.window_requests.try_recv()
        {
            match request {
                WindowRequest::Open(title, shape) => {
                    self.open_window(event_loop, root, title.as_deref(), shape);
                }
                WindowRequest::Close if root == ROOT_TAG => self.end(event_loop),
                WindowRequest::Close => app.close_window(root),
                request => {
                    if let Some(window) = app.window(root) {
                        window.handle_request(request, &self.details.name);
                    }
                }
            }
        }
    }

    /// Closes the windows, and lets the app finish what it does, like saving something.
    fn end(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(app) = self.running.take() else {
            return;
        };
        if app.main.is_paused() {
            // It would only go on if the user could continue it.
            event_loop.exit();
            return;
        }
        let RunningApp { runtime, known, .. } = app;
        if known.is_visible {
            runtime.set_visible(false);
        }
        if known.is_focused {
            runtime.set_focused(false);
        }
        runtime.finish();
        self.ending = Some(EndingApp {
            _runtime: runtime,
            deadline: Instant::now() + END_PATIENCE,
        });
    }

    /// Opens another window, for the app to put something in.
    fn open_window(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        root: i32,
        title: Option<&str>,
        shape: WindowShape,
    ) {
        let Some(app) = &mut self.running else {
            return;
        };
        let opening = Opening {
            root,
            title: title.unwrap_or(&self.details.name),
            shape,
            color_scheme: app.color_scheme,
            background: self.app.background,
            buttons: self.buttons,
        };
        let (window, accessibility) = window::create(
            event_loop,
            &self.details.id,
            &opening,
            &self.preferences,
            self.proxy.clone(),
        );
        let metrics = window::metrics(
            &*window,
            window::size(&*window, shape.has_custom_title_bar),
            self.font_scale,
            app.main.direction(),
        );
        app.runtime.open_window(root, metrics);
        app.others.push(OpenWindow::new(
            &opening,
            AppParts {
                runtime: Rc::clone(&app.runtime),
                shortcuts: Arc::clone(&app.shortcuts),
                metrics,
            },
            WindowParts::new(window, accessibility),
            &self.preferences,
            self.proxy.clone(),
        ));
    }

    /// Does what another thread asked for.
    fn wake(&mut self, event_loop: &dyn ActiveEventLoop, wake: Wake) {
        if self.ending.is_some() {
            match wake {
                Wake::Finished => event_loop.exit(),
                Wake::Clipboard(request) => self.clipboard.handle(event_loop, request),
                _ => {}
            }
            return;
        }
        // The app may not run yet.
        match wake {
            Wake::Preferences(preferences) => self.preferences = preferences,
            Wake::TextSize(font_scale) => self.font_scale = font_scale,
            Wake::WindowButtons(buttons) => self.buttons = buttons,
            _ => {}
        }
        match (wake, &mut self.running) {
            (Wake::Reload, _) => {
                if let Some(server) = &mut self.server {
                    server.load();
                }
            }
            (Wake::Script(script), _) => {
                self.show(event_loop, Some(script));
            }
            (Wake::NoScript(problem), _) => self.show_problem(event_loop, problem),
            (Wake::Edited, running) => {
                if let Some(server) = &mut self.server {
                    server.edited();
                    // Otherwise the app updates itself.
                    if running.as_ref().is_some_and(|app| app.main.has_problem()) {
                        server.retry();
                    }
                }
            }
            (Wake::CloseRequested(root), Some(app)) => {
                let window = app.window(root);
                // While the app is stuck, only the main window closes without it.
                if window.is_some_and(OpenWindow::request_close) && root == ROOT_TAG {
                    self.end(event_loop);
                }
            }
            (Wake::Windows, _) => self.handle_window_requests(event_loop),
            (Wake::Clipboard(request), _) => self.clipboard.handle(event_loop, request),
            (Wake::Finished, _) | (_, None) => {}
            (Wake::Failed, Some(app)) => {
                // It may have been the last app's.
                if let Some(problem) = app.failure.get().cloned() {
                    self.show_problem(event_loop, problem);
                }
            }
            (Wake::Paused(is_paused), Some(app)) => {
                for window in app.windows() {
                    window.set_paused(is_paused, self.font_scale);
                }
            }
            (Wake::Errors, Some(app)) => {
                // Those are the last app's then.
                if !app.main.has_problem() {
                    app.runtime.start_errors();
                    // It may be behind the one that's in use, or on another screen.
                    if app.others.iter().any(OpenWindow::is_focused) {
                        app.main.ask_for_attention();
                    }
                }
            }
            (Wake::Frame, Some(app)) => app.request_frame(),
            (Wake::Changed(root), Some(app)) => {
                if let Some(window) = app.window(root) {
                    window.request_frame();
                }
            }
            (Wake::Redraw(root), Some(app)) => {
                if let Some(window) = app.window(root) {
                    window.request_redraw();
                }
            }
            (Wake::ImageProgress, Some(app)) => {
                app.windows().for_each(OpenWindow::report_image_progress);
            }
            (Wake::ImageDone, Some(app)) => {
                app.windows()
                    .filter(|window| window.awaits_images())
                    .for_each(OpenWindow::request_frame);
            }
            (Wake::Image(request), Some(app)) => app.find_image(request),
            (Wake::Accessibility(root), Some(app)) => {
                if let Some(window) = app.window(root) {
                    window.update_accessibility();
                }
            }
            (Wake::Announcement { text, is_urgent }, Some(app)) => {
                app.announce(&text, is_urgent);
            }
            (Wake::Assist(root, request), Some(app)) => {
                if let Some(window) = app.window(root) {
                    window.assist(&request);
                }
            }
            (Wake::Paste(root, place, paste), Some(app)) => {
                if let Some(window) = app.window(root) {
                    window.paste(place, &paste);
                }
            }
            (Wake::Dropped(event), Some(app)) => app.runtime.drag(&event),
            (Wake::Preferences(preferences), Some(app)) => {
                app.runtime.set_preferences(preferences);
                let chosen = app.color_scheme;
                for window in app.windows() {
                    window.set_reduced_motion(preferences.reduced_motion);
                    window.set_color_scheme(preferences.color_scheme, chosen);
                }
            }
            (Wake::TextSize(font_scale), Some(app)) => {
                for window in app.windows() {
                    window.resize(font_scale);
                }
            }
            (Wake::WindowButtons(buttons), Some(app)) => {
                app.buttons.set(buttons);
                app.windows().for_each(|window| window.set_buttons(buttons));
            }
            (Wake::ColorSchemeChosen(color_scheme), Some(app)) => {
                app.color_scheme = color_scheme;
                for window in app.windows() {
                    window.set_color_scheme(self.preferences.color_scheme, color_scheme);
                }
            }
        }
    }
}

impl RunningApp {
    fn windows(&mut self) -> impl Iterator<Item = &mut OpenWindow> {
        iter::once(&mut self.main).chain(&mut self.others)
    }

    /// The one whose root view has this tag, unless it's closed.
    fn window(&mut self, root: i32) -> Option<&mut OpenWindow> {
        self.windows().find(|window| window.root() == root)
    }

    fn close_window(&mut self, root: i32) {
        let index = self.others.iter().position(|window| window.root() == root);
        if let Some(index) = index {
            self.others.remove(index).leave_app();
            self.runtime.close_window(root);
            if root == self.paced_by {
                self.paced_by = ROOT_TAG;
                self.request_frame();
            }
        }
    }

    /// Tells the app what changed for all its windows together.
    fn report_windows(&mut self) {
        let mut known = Known {
            is_visible: false,
            is_focused: false,
            is_assisted: false,
        };
        for window in self.windows() {
            known.is_visible |= window.is_shown();
            known.is_focused |= window.is_focused();
            known.is_assisted |= window.is_assisted();
        }
        let last = mem::replace(&mut self.known, known);
        if known.is_visible != last.is_visible {
            self.runtime.set_visible(known.is_visible);
        }
        if known.is_focused != last.is_focused {
            self.runtime.set_focused(known.is_focused);
        }
        if known.is_assisted != last.is_assisted {
            self.runtime.set_assisted(known.is_assisted);
        }
    }

    /// For what doesn't say which window it's in.
    fn request_frame(&mut self) {
        if let Some(window) = self.window(self.paced_by) {
            window.request_frame();
        }
        if matches!(self.awaited, Awaited::Nothing) {
            self.awaited = Awaited::Frame(Instant::now());
        }
    }

    /// Asks the other windows for the frame if it's late, and returns when it would be.
    fn check_frame(&mut self) -> Option<Instant> {
        let Awaited::Frame(since) = self.awaited else {
            return None;
        };
        if self.others.is_empty() {
            return None;
        }
        let end = since + FRAME_PATIENCE;
        if Instant::now() < end {
            return Some(end);
        }
        self.awaited = Awaited::FrameOfAny;
        self.windows().for_each(|window| window.request_redraw());
        None
    }

    /// Has screen readers say something, which listen to the window with the keyboard.
    fn announce(&mut self, text: &str, is_urgent: bool) {
        let focused = self.others.iter_mut().find(|window| window.is_focused());
        focused.unwrap_or(&mut self.main).announce(text, is_urgent);
    }

    fn find_image(&mut self, request: ImageRequest) {
        match request {
            ImageRequest::Size(source, promise) => {
                self.images
                    .measure(source, move |size| promise.settle(size));
            }
            ImageRequest::Prefetch(source, promise) => {
                self.images
                    .prefetch(source, move |is_kept| promise.settle(is_kept));
            }
            ImageRequest::Query(uris, promise) => {
                self.images
                    .query(uris, move |images| promise.resolve(images));
            }
        }
    }
}

impl ApplicationHandler for Host<'_> {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.running.is_none()
            && self.ending.is_none()
            && let Some(script) = self.script.clone()
        {
            self.running = Some(self.open(event_loop, Some(script)));
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        // What's asked for meanwhile comes the next time, so that windows get their turn.
        for wake in self.wakes.try_iter().collect::<Vec<_>>() {
            self.wake(event_loop, wake);
        }
    }

    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let WindowEvent::DataTransferReceived { serial, value, .. } = &event {
            self.clipboard.receive(*serial, &**value);
            if let Some(app) = &mut self.running {
                for window in app.windows() {
                    window.receive_drag(event_loop, *serial, &**value);
                }
            }
            return;
        }
        let Some(app) = &mut self.running else {
            return;
        };
        let mut windows = iter::once(&mut app.main).chain(&mut app.others);
        // It may have closed.
        let Some(window) = windows.find(|window| window.id() == id) else {
            return;
        };
        window.tell_assistance(&event);
        match event {
            WindowEvent::CloseRequested => {
                self.proxy.send(Wake::CloseRequested(window.root()));
            }
            WindowEvent::RedrawRequested => {
                // Its size may be the same as before, and then this is all that Wayland
                // causes. It doesn't say when the window moves either.
                if cfg!(target_os = "linux") {
                    window.report_state();
                    window.report_metrics(self.font_scale);
                }
                if matches!(app.awaited, Awaited::FrameOfAny) {
                    app.paced_by = window.root();
                }
                let runs_app = window.root() == app.paced_by;
                if runs_app {
                    app.awaited = Awaited::Nothing;
                }
                window.draw(&mut app.images, runs_app);
            }
            WindowEvent::DragEntered { id, position } => {
                window.enter_drag(event_loop, id, position);
            }
            WindowEvent::DragPosition { id, position, .. } => {
                window.move_drag(event_loop, id, position);
            }
            WindowEvent::DragDropped { id, .. } => window.drop_files(id),
            WindowEvent::DragLeft { id } => window.leave_drag(id),
            event => match &self.debugger {
                Some(debugger) if window.resumes(&event) => debugger.resume(),
                _ => window.handle(event, self.font_scale),
            },
        }
    }

    fn new_events(&mut self, _: &dyn ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(app)) = (cause, &mut self.running) {
            app.windows().for_each(|window| window.redraw_if_due());
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        let paste = self.clipboard.check_time();
        if let Some(app) = &self.ending {
            if Instant::now() >= app.deadline {
                event_loop.exit();
            }
            let next = paste.map_or(app.deadline, |paste| paste.min(app.deadline));
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            return;
        }
        let next = self.running.as_mut().and_then(|app| {
            app.report_windows();
            let frame = app.check_frame();
            let changes = app.windows().filter_map(OpenWindow::check_time);
            changes.chain(frame).min()
        });
        let next = next.into_iter().chain(paste).min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
