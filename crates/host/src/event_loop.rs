//! Runs an app: starts it, and passes on what happens to it and its window.

use std::{
    rc::Rc,
    sync::{Arc, OnceLock},
};

use cache::Cache;
use network::Client;
use runtime::{
    ClipboardRequest, ColorScheme, Debugger, ImageRequest, Preferences, Runtime, WindowRequest,
};
use text::FontFile;
use url::Url;
#[cfg(target_os = "linux")]
use winit::platform::wayland::ActiveEventLoopExtWayland;
use winit::{
    application::ApplicationHandler,
    error::EventLoopError,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

use crate::{
    App, appearance,
    clipboard::{Board, Clipboard},
    delegate::{HostDelegate, Wake},
    development::DevServer,
    direction,
    image_loader::{Change, ImageLoader},
    text_size,
    window::{self, AppParts, OpenWindow, WindowParts},
    words,
};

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
        running: None,
    })
}

struct Host<'a> {
    app: &'a App<'a>,
    fonts: &'a [FontFile],
    /// In development mode it's sent by Metro instead, and then the app starts.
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
    running: Option<RunningApp>,
}

struct RunningApp {
    /// Why the script failed, once it has.
    failure: Arc<OnceLock<String>>,
    images: ImageLoader,
    clipboard: Rc<Clipboard>,
    /// The app's choice, if it doesn't follow the system.
    color_scheme: Option<ColorScheme>,
    /// Without a script while there's a problem.
    runtime: Rc<Runtime>,
    window: OpenWindow,
}

struct StartedApp {
    failure: Arc<OnceLock<String>>,
    images: ImageLoader,
    parts: AppParts,
}

impl Host<'_> {
    /// Without a script, there's a window but no app.
    fn open(&self, event_loop: &ActiveEventLoop, script: Option<&[u8]>) -> RunningApp {
        let (window, accessibility) =
            window::create(event_loop, self.app, &self.preferences, self.proxy.clone());
        let clipboard = Rc::new(Clipboard::new(event_loop.owned_display_handle()));
        // The app starts on its own thread while the renderer does on this one.
        let app = self.start_app(script, clipboard, &window);
        self.show_app(app, WindowParts::new(window, accessibility))
    }

    /// Starts the app again in its window, with another script.
    fn reload(&self, running: RunningApp, script: Option<&[u8]>) -> RunningApp {
        let RunningApp {
            images,
            clipboard,
            runtime,
            window,
            ..
        } = running;
        let window = window.into_parts(self.app.title, &self.preferences);
        // This ends the old app.
        drop((runtime, images));
        let app = self.start_app(script, clipboard, window.window());
        let mut running = self.show_app(app, window);
        running.window.report_all();
        running
    }

    /// Puts an app that just started in its window.
    fn show_app(&self, app: StartedApp, window: WindowParts) -> RunningApp {
        let StartedApp {
            failure,
            images,
            parts,
        } = app;
        RunningApp {
            failure,
            images,
            clipboard: Rc::clone(&parts.clipboard),
            color_scheme: None,
            runtime: Rc::clone(&parts.runtime),
            window: OpenWindow::new(
                self.app.title,
                parts,
                window,
                &self.preferences,
                self.proxy.clone(),
            ),
        }
    }

    fn start_app(
        &self,
        script: Option<&[u8]>,
        clipboard: Rc<Clipboard>,
        window: &Window,
    ) -> StartedApp {
        let (direction, i18n_manager) = direction::start(self.app.id);
        let metrics = window::metrics(window, self.font_scale, direction);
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
            failure,
            images,
            parts: AppParts {
                runtime: Rc::new(runtime),
                clipboard,
                shortcuts,
                metrics,
            },
        }
    }

    /// Shows why there's no app, until there's a script again.
    fn show_problem(&mut self, event_loop: &ActiveEventLoop, problem: String) {
        self.show(event_loop, None).window.show_problem(problem);
        if let Some(server) = &mut self.server {
            server.retry();
        }
    }

    /// Shows the app in its window, which may have to open first.
    fn show(&mut self, event_loop: &ActiveEventLoop, script: Option<&[u8]>) -> &mut RunningApp {
        let running = match self.running.take() {
            Some(running) => self.reload(running, script),
            None => self.open(event_loop, script),
        };
        self.running.insert(running)
    }
}

impl RunningApp {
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

    fn use_clipboard(&self, request: ClipboardRequest) {
        match request {
            ClipboardRequest::Write(text) => self.clipboard.write(Board::Clipboard, text),
            ClipboardRequest::Read(promise) => {
                let answer = move |text: String| promise.resolve(&text);
                self.clipboard.read(Board::Clipboard, answer);
            }
        }
    }
}

impl ApplicationHandler<Wake> for Host<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_none()
            && let Some(script) = &self.script
        {
            self.running = Some(self.open(event_loop, Some(script)));
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, wake: Wake) {
        // The app may not run yet.
        match wake {
            Wake::Preferences(preferences) => self.preferences = preferences,
            Wake::TextSize(font_scale) => self.font_scale = font_scale,
            _ => {}
        }
        match (wake, &mut self.running) {
            (Wake::Reload, _) => {
                if let Some(server) = &mut self.server {
                    server.load();
                }
            }
            (Wake::Script(script), _) => {
                self.show(event_loop, Some(&script));
            }
            (Wake::NoScript(problem), _) => self.show_problem(event_loop, problem),
            (Wake::Edited, running) => {
                if let Some(server) = &mut self.server {
                    server.edited();
                    // Otherwise the app updates itself.
                    if running.as_ref().is_some_and(|app| app.window.has_problem()) {
                        server.retry();
                    }
                }
            }
            (_, None) => {}
            (Wake::Failed, Some(app)) => {
                // It may have been the last app's.
                if let Some(problem) = app.failure.get().cloned() {
                    self.show_problem(event_loop, problem);
                }
            }
            (Wake::Paused(is_paused), Some(app)) => {
                app.window.set_paused(is_paused, self.font_scale);
            }
            (Wake::Errors, Some(app)) => {
                // Those are the last app's then.
                if !app.window.has_problem() {
                    app.runtime.start_errors();
                }
            }
            (Wake::Frame, Some(app)) => app.window.request_frame(),
            (Wake::ImageProgress, Some(app)) => app.window.report_image_progress(),
            (Wake::Image(request), Some(app)) => app.find_image(request),
            (Wake::Accessibility, Some(app)) => app.window.assistance_changed(),
            (Wake::Announcement { text, is_urgent }, Some(app)) => {
                app.window.announce(&text, is_urgent);
            }
            (Wake::Assist(request), Some(app)) => app.window.assist(&request),
            (Wake::Clipboard(request), Some(app)) => app.use_clipboard(request),
            (Wake::Paste(place, text), Some(app)) => app.window.paste_text(place, &text),
            (Wake::Preferences(preferences), Some(app)) => {
                app.runtime.set_preferences(preferences);
                app.window.set_reduced_motion(preferences.reduced_motion);
                app.window
                    .set_color_scheme(preferences.color_scheme, app.color_scheme);
            }
            (Wake::Window(WindowRequest::Close), Some(_)) => event_loop.exit(),
            (Wake::Window(request), Some(app)) => {
                app.window.handle_request(request, self.app.title);
            }
            (Wake::TextSize(font_scale), Some(app)) => app.window.resize(font_scale),
            (Wake::ColorSchemeChosen(color_scheme), Some(app)) => {
                app.color_scheme = color_scheme;
                app.window
                    .set_color_scheme(self.preferences.color_scheme, color_scheme);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(app) = &mut self.running else {
            return;
        };
        let window = &mut app.window;
        window.tell_assistance(&event);
        match event {
            WindowEvent::CloseRequested => {
                if window.request_close() {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                // Its size may be the same as before, and then this is all that Wayland
                // causes. It doesn't say when the window moves either. It's not for X11,
                // where the server has to be asked.
                #[cfg(target_os = "linux")]
                if event_loop.is_wayland() {
                    window.report_state();
                    window.report_metrics(self.font_scale);
                }
                window.draw(&mut app.images);
            }
            event => match &self.debugger {
                Some(debugger) if window.resumes(&event) => debugger.resume(),
                _ => window.handle(event, self.font_scale),
            },
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(app)) = (cause, &self.running) {
            app.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self.running.as_mut().and_then(|app| {
            app.window.check_time();
            app.window.next_change()
        });
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // The window has to go before the event loop it belongs to.
        self.running = None;
    }
}
