use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use accesskit::ActionRequest;
use anyrender::{PaintScene, WindowRenderer, recording::Scene};
use anyrender_skia::SkiaWindowRenderer;
use cache::Cache;
use kurbo::{Affine, Point, Size, Vec2};
use network::Client;
use runtime::{
    ClipboardRequest, ColorScheme, DragPhase, ImageRequest, KeyPress, Modifiers, Offset,
    Preferences, Runtime, WindowMetrics,
};
use text::{FontFile, Unit};
use url::Url;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    error::EventLoopError,
    event::{
        ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, StartCause, TouchPhase,
        WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, NamedKey, PhysicalKey},
    platform::modifier_supplement::KeyEventExtModifierSupplement,
    window::{Window, WindowId},
};

use crate::{
    App,
    accessibility::Accessibility,
    appearance,
    blink::Blink,
    clipboard::{Board, Clipboard},
    delegate::{HostDelegate, Place, Wake},
    development::DevServer,
    downloads::Progress,
    frames::Frames,
    image::ImageEvent,
    image_loader::{Change, Failure, ImageLoader},
    input::Pointer,
    input_method::InputMethod,
    keys::{self, Edit},
    menu::{Look, Menu, Pressed},
    shortcuts::{self, Press, Shortcuts},
    text_size,
    tree::{KeyScroll, Request, ViewTree},
};

/// How far one click of a mouse wheel or an arrow key scrolls, in logical pixels.
const SCROLL_STEP: f64 = 50.0;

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
    event_loop.run_app(&mut Host {
        app,
        fonts,
        script,
        url,
        server,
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
    proxy: EventLoopProxy<Wake>,
    preferences: Preferences,
    /// How much larger than usual the user wants text.
    font_scale: f32,
    open: Option<OpenWindow>,
}

struct OpenWindow {
    runtime: Runtime,
    metrics: WindowMetrics,
    tree: ViewTree,
    images: ImageLoader,
    pointer: Pointer,
    shortcuts: Arc<Mutex<Shortcuts>>,
    /// The keys that are held after a shortcut, which nothing else hears of.
    shortcut_keys: HashSet<PhysicalKey>,
    /// The view that fingers on a touchpad are scrolling.
    dragged: Option<i32>,
    renderer: SkiaWindowRenderer,
    accessibility: Accessibility,
    title: String,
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

impl Host<'_> {
    fn open(&self, event_loop: &ActiveEventLoop, script: &[u8]) -> OpenWindow {
        let attributes = Window::default_attributes()
            .with_title(self.app.title)
            .with_theme(appearance::theme(self.preferences.color_scheme, None))
            // Assistive tools have to know of it before it's shown.
            .with_visible(false);
        let window = event_loop
            .create_window(attributes)
            .expect("failed to create a window");
        let accessibility = Accessibility::new(event_loop, &window, self.proxy.clone());
        window.set_visible(true);
        let window = Arc::new(window);

        // The app starts on its own thread while the renderer does on this one.
        let metrics = metrics(&window, self.font_scale);
        let (runtime, images, shortcuts) = self.start_app(script, metrics);

        let size = window.inner_size();
        let mut renderer = SkiaWindowRenderer::new();
        // On desktop this finishes before returning.
        renderer.resume(window.clone(), size.width, size.height, || {});
        assert!(renderer.complete_resume(), "the renderer didn't start");
        window.request_redraw();
        OpenWindow {
            runtime,
            metrics,
            tree: self.tree(),
            images,
            pointer: Pointer::default(),
            shortcuts,
            shortcut_keys: HashSet::new(),
            dragged: None,
            renderer,
            accessibility,
            title: self.app.title.to_owned(),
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
    fn reload(&self, open: OpenWindow, script: &[u8]) -> OpenWindow {
        let OpenWindow {
            runtime,
            images,
            pointer,
            shortcut_keys,
            renderer,
            accessibility,
            title,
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
        window.set_theme(appearance::theme(self.preferences.color_scheme, None));

        let metrics = metrics(&window, self.font_scale);
        let (runtime, images, shortcuts) = self.start_app(script, metrics);
        let open = OpenWindow {
            runtime,
            metrics,
            tree: self.tree(),
            images,
            pointer: pointer.for_new_app(),
            shortcuts,
            shortcut_keys,
            dragged: None,
            renderer,
            accessibility,
            title,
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
        open.report_assistance();
        open.window.request_redraw();
        open
    }

    fn tree(&self) -> ViewTree {
        let mut tree = ViewTree::new();
        tree.reduces_motion = self.preferences.reduced_motion;
        tree
    }

    fn start_app(
        &self,
        script: &[u8],
        metrics: WindowMetrics,
    ) -> (Runtime, ImageLoader, Arc<Mutex<Shortcuts>>) {
        let client = Arc::new(Client::default());
        let shortcuts = Arc::default();
        let delegate = HostDelegate {
            proxy: self.proxy.clone(),
            sources: self.server.as_ref().map(DevServer::sources),
            shortcuts: Arc::clone(&shortcuts),
        };
        let runtime = Runtime::new(
            delegate,
            client.clone(),
            self.fonts,
            metrics,
            self.preferences,
        );
        runtime.load_script(script, self.url.as_str());
        if self.server.is_some() {
            runtime.start_fast_refresh(self.url);
        }
        runtime.start_app(self.app.component);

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
        (runtime, images, shortcuts)
    }
}

impl OpenWindow {
    fn resize(&mut self, font_scale: f32) {
        self.close_menu();
        self.frames.forget();
        let metrics = metrics(&self.window, font_scale);
        // A minimized window on Windows has no size. The app keeps its layout.
        if metrics != self.metrics && metrics.width > 0.0 && metrics.height > 0.0 {
            self.metrics = metrics;
            self.runtime.resize(metrics);
        }
        self.report_visibility();
        self.window.request_redraw();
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
        self.report_scrolling();
        // What animations changed and what follows the scrolling.
        self.tree.apply(self.runtime.take_transaction());
        let is_moving = self.tree.move_modals(Instant::now());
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
        self.tree.shows_cursor = self.blink.update(cursor, Instant::now());
        if self.menu.is_none() {
            self.pointer.follow_views(&self.tree, &self.runtime);
            self.pointer.update_cursor(&self.window);
        }
        let scale = self.window.scale_factor();
        for (tag, event) in self.tree.load_images(&mut self.images, scale) {
            self.report_image(tag, &event);
        }
        self.update_accessibility();
        self.renderer.set_size(physical.width, physical.height);
        let size: LogicalSize<f64> = physical.to_logical(scale);
        let size = Size::new(size.width, size.height);
        // While the window is hidden, one that waits to be shown stops the next.
        if is_compared && !is_moving && !self.is_occluded {
            let mut scene = Scene::default();
            draw_window(&self.tree, self.menu.as_ref(), &mut scene, size, scale);
            if self.frames.is_shown(scene) {
                self.frames.leave_out(Instant::now(), self.frame_interval());
                return;
            }
        } else {
            self.frames.forget();
        }
        self.window.pre_present_notify();
        self.renderer
            .render(|scene| draw_window(&self.tree, self.menu.as_ref(), scene, size, scale));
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

    /// Opens the menu of the text that was pressed or has the focus, at a point in the
    /// window.
    fn open_menu(&mut self, at: Point) {
        self.tree.interrupt_composing();
        if let Some((text, offer)) = self.tree.menu() {
            let scale = self.window.scale_factor();
            let size: LogicalSize<f64> = self.window.inner_size().to_logical(scale);
            let look = Look {
                is_dark: self.color_scheme.unwrap_or(self.system_color_scheme) == ColorScheme::Dark,
                font_scale: self.metrics.font_scale,
                scale,
            };
            let size = Size::new(size.width, size.height);
            self.menu = Some(Menu::new(text, at, size, offer, self.runtime.text(), look));
            self.pointer.reset_cursor(&self.window);
        }
        self.report_text();
    }

    fn close_menu(&mut self) {
        let Some(menu) = self.menu.take() else {
            return;
        };
        // Nothing else heard of the mouse meanwhile.
        if let Some(position) = menu.mouse {
            self.pointer.move_to(position, &self.tree, &self.runtime);
        }
        self.update_input_method();
        self.window.request_redraw();
    }

    fn use_menu(&mut self, pressed: Pressed) {
        match pressed {
            Pressed::Nothing => self.window.request_redraw(),
            Pressed::Close => self.close_menu(),
            Pressed::Pick(edit) => {
                self.close_menu();
                self.edit_text(&edit, false);
                self.report_text();
            }
        }
    }

    /// Returns whether a menu is open that keeps the mouse button for itself.
    fn press_on_menu(&mut self, button: MouseButton) -> bool {
        let Some(menu) = &self.menu else {
            return false;
        };
        let position = menu.mouse.or(self.pointer.position());
        if position.is_some_and(|position| menu.contains(position)) {
            return true;
        }
        self.close_menu();
        // That one can open another right away.
        button != MouseButton::Right
    }

    /// Picks what's under the mouse.
    fn release_on_menu(&mut self) {
        if let Some(menu) = &self.menu
            && let Some(edit) = menu.mouse.and_then(|position| menu.pick_at(position))
        {
            self.use_menu(Pressed::Pick(edit));
        }
    }

    fn scroll(&mut self, delta: MouseScrollDelta, phase: TouchPhase) {
        if self.menu.is_some() {
            return;
        }
        let (delta, is_drag) = match delta {
            MouseScrollDelta::LineDelta(x, y) => {
                (Vec2::new(x.into(), y.into()) * SCROLL_STEP, false)
            }
            MouseScrollDelta::PixelDelta(delta) => {
                let delta = delta.to_logical::<f64>(self.window.scale_factor());
                (Vec2::new(delta.x, delta.y), true)
            }
        };
        // It says how the content moves, which is the other way.
        if let Some(tag) = self
            .pointer
            .position()
            .and_then(|position| self.tree.scroll(position, -delta))
        {
            if is_drag && self.dragged.is_none() {
                self.dragged = Some(tag);
                self.report_drag(tag, DragPhase::Start);
            }
            // What's under a mouse that selects is another text now.
            self.drag_text();
            self.window.request_redraw();
        }
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
            && let Some(tag) = self.dragged.take()
        {
            self.report_scrolling();
            self.report_drag(tag, DragPhase::End);
        }
    }

    fn report_drag(&self, tag: i32, phase: DragPhase) {
        if let Some(scroll) = self.tree.scroll_offset(tag) {
            self.runtime.dragged(tag, phase, offset(scroll));
        }
    }

    fn press_key(&mut self, event: &KeyEvent) {
        if let Some(menu) = &mut self.menu {
            // The app doesn't hear of its release either.
            self.shortcut_keys.insert(event.physical_key);
            if let Key::Named(key) = event.logical_key {
                let pressed = menu.press_key(key);
                self.use_menu(pressed);
            }
            return;
        }
        self.input_method.forget_kept();
        let press = Press {
            logical: &event.logical_key,
            unmodified: &event.key_without_modifiers(),
            physical: event.physical_key,
            modifiers: self.pointer.modifiers(),
        };
        let has_field = self.tree.focused_field().is_some();
        let edit = (has_field || self.tree.has_selection())
            .then(|| Edit::from_key(&press, event.text.as_deref()))
            .flatten();
        if self.close_modal(event) {
            return;
        }
        if self.press_shortcut(event, &press, has_field && edit.is_some()) {
            return;
        }
        self.report_key(event);
        if let Some(edit) = edit
            && self.edit_text(&edit, event.repeat)
        {
            self.report_text();
            return;
        }
        let Modifiers {
            ctrl,
            shift,
            alt,
            meta,
        } = self.pointer.modifiers();
        // With those, a key means something else.
        if ctrl || alt || meta {
            return;
        }
        let Key::Named(key) = event.logical_key else {
            return;
        };
        let focused = self.tree.focused();
        match (key, focused) {
            (NamedKey::Tab, _) => {
                self.tree.move_focus(shift);
                self.report_text();
            }
            (NamedKey::ContextMenu, _) => self.open_menu_at_cursor(),
            (NamedKey::F10, _) if shift => self.open_menu_at_cursor(),
            (NamedKey::Enter | NamedKey::Space, Some(tag))
                if self.tree.focused_field().is_none() =>
            {
                if !event.repeat {
                    self.runtime.press(tag);
                }
            }
            _ => {
                if let Some(scroll) = key_scroll(key, shift)
                    && self.tree.scroll_with_key(scroll)
                {
                    self.window.request_redraw();
                }
            }
        }
    }

    fn open_menu_at_cursor(&mut self) {
        if let Some(cursor) = self.tree.cursor_area() {
            self.open_menu(Point::new(cursor.x0, cursor.y1));
            if let Some(menu) = &mut self.menu {
                menu.highlight_first();
            }
        }
    }

    /// Asks the app to close the modal in front if the key does that. Returns whether it
    /// does.
    fn close_modal(&self, event: &KeyEvent) -> bool {
        let is_escape = event.logical_key == Key::Named(NamedKey::Escape)
            && self.pointer.modifiers() == Modifiers::default();
        let Some(modal) = self.tree.front_modal().filter(|_| is_escape) else {
            return false;
        };
        self.report_key(event);
        if !event.repeat {
            self.runtime.request_close(modal);
        }
        true
    }

    /// Returns whether the key means something in the focused `TextInput`, or else for the
    /// text that's selected.
    fn edit_text(&mut self, edit: &Edit, is_repeated: bool) -> bool {
        let copied = match edit {
            Edit::Cut => self.tree.cut_from_field(),
            Edit::Copy => self.tree.selected_text(),
            Edit::Paste => {
                if let Some(tag) = self.tree.focused_field() {
                    self.paste(Board::Clipboard, Place::Field(tag));
                }
                None
            }
            _ => {
                let is_handled =
                    self.tree.edit_field(edit, is_repeated) || self.tree.select_with_key(edit);
                if edit.selects() {
                    self.share_selection();
                }
                return is_handled;
            }
        };
        if let Some(text) = copied {
            self.clipboard.write(Board::Clipboard, text);
        }
        true
    }

    /// Asks for the text, which comes with [`Wake::Paste`].
    fn paste(&self, board: Board, place: Place) {
        let proxy = self.proxy.clone();
        self.clipboard.read(board, move |text| {
            if !text.is_empty() {
                let _ = proxy.send_event(Wake::Paste(place, text));
            }
        });
    }

    /// Lets the middle mouse button paste what's selected.
    fn share_selection(&self) {
        if cfg!(target_os = "linux")
            && let Some(text) = self.tree.selected_text()
        {
            self.clipboard.write(Board::Selection, text);
        }
    }

    fn release_key(&mut self, event: &KeyEvent) {
        if !self.shortcut_keys.remove(&event.physical_key) {
            self.report_key(event);
        }
    }

    /// Returns whether the key belongs to a shortcut, which then ran if it wasn't held
    /// already. While typing, keys without Ctrl and the like belong to the text.
    fn press_shortcut(&mut self, event: &KeyEvent, press: &Press, is_typing: bool) -> bool {
        if event.repeat {
            return self.shortcut_keys.contains(&event.physical_key);
        }
        let Modifiers {
            ctrl, alt, meta, ..
        } = press.modifiers;
        if is_typing && !ctrl && !alt && !meta {
            return false;
        }
        let shortcut = shortcuts::find(&self.shortcuts.lock().unwrap(), press);
        if let Some(id) = shortcut {
            self.shortcut_keys.insert(event.physical_key);
            self.runtime.shortcut(id);
        }
        shortcut.is_some()
    }

    /// Tells the view that has the focus.
    fn report_key(&self, event: &KeyEvent) {
        if let Some(tag) = self.tree.focused() {
            let key = KeyPress {
                is_down: event.state == ElementState::Pressed,
                key: keys::key(&event.logical_key),
                code: keys::code(event.physical_key),
                modifiers: self.pointer.modifiers(),
                is_repeated: event.repeat,
            };
            self.runtime.key(tag, &key);
        }
    }

    /// Has to come before the focus is reported, as a field ends with that.
    fn report_editing(&mut self) {
        for (tag, event) in self.tree.take_field_events() {
            self.runtime.text_input(tag, &event);
        }
    }

    /// Puts the focus and the text cursor where the main button was pressed.
    fn press_text(&mut self) {
        let pressed = self.pointer.pressed();
        let before = self.tree.focused_field();
        self.tree.focus_pressed(pressed.map(|target| target.tag));
        if let Some(position) = self.pointer.position() {
            let unit = match self.pointer.clicks() % 3 {
                1 => Unit::Character,
                2 => Unit::Word,
                _ => Unit::Paragraph,
            };
            let extend = self.pointer.modifiers().shift;
            self.tree.press_selection(pressed, position, unit, extend);
            if let Some(target) = pressed {
                let was_focused = before == Some(target.tag);
                self.tree
                    .press_field(target, position, unit, extend, was_focused);
            }
        }
        self.report_text();
    }

    /// Has to be called after a `TextInput` or the focus may have changed.
    fn report_text(&mut self) {
        self.report_editing();
        self.report_focus();
        self.update_input_method();
        self.window.request_redraw();
    }

    /// Has to be called after the focus may have changed.
    fn update_input_method(&mut self) {
        let unfinished = self.tree.take_interrupted();
        let field = self.tree.typing_field().filter(|_| self.menu.is_none());
        self.input_method.set_field(&self.window, field, unfinished);
    }

    fn handle_input_method(&mut self, event: Ime) {
        match event {
            Ime::Enabled => {
                self.input_method.forget_area();
                self.window.request_redraw();
                return;
            }
            Ime::Preedit(text, cursor) => {
                if !text.is_empty() {
                    self.input_method.forget_kept();
                }
                let cursor = cursor.map(|(start, end)| start.min(end)..start.max(end));
                self.tree.compose(text, cursor);
            }
            Ime::Commit(text) => {
                if !self.input_method.is_kept(&text) {
                    self.tree.commit(&text);
                }
            }
            // The window may have lost the keyboard.
            Ime::Disabled => self.tree.interrupt_composing(),
        }
        self.report_text();
    }

    fn drag_text(&mut self) {
        let (Some(target), Some(position)) = (self.pointer.pressed(), self.pointer.position())
        else {
            return;
        };
        if self.tree.is_selecting(target.tag) {
            if self.pointer.select_text(&self.runtime) {
                self.tree.drag_selection(position);
                self.window.request_redraw();
            }
        } else if self.tree.drag_field(target.tag, position) {
            self.report_editing();
            self.window.request_redraw();
        }
    }

    fn report_focus(&mut self) {
        if let Some((lost, got)) = self.tree.take_focus_change() {
            if let Some(tag) = lost {
                self.runtime.focus_changed(tag, false);
            }
            if let Some(tag) = got {
                self.runtime.focus_changed(tag, true);
            }
        }
    }

    fn report_scrolling(&mut self) {
        for (tag, scroll) in self.tree.take_scrolled() {
            self.runtime.scrolled(tag, offset(scroll));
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
    scene: &mut impl PaintScene,
    size: Size,
    scale: f64,
) {
    let transform = Affine::scale(scale);
    tree.draw(scene, size, transform);
    if let Some(menu) = menu {
        menu.draw(scene, transform);
    }
}

/// How a key scrolls, if it does.
fn key_scroll(key: NamedKey, shift: bool) -> Option<KeyScroll> {
    let by = |x, y| KeyScroll::By(Vec2::new(x, y) * SCROLL_STEP);
    Some(match key {
        NamedKey::ArrowUp => by(0.0, -1.0),
        NamedKey::ArrowDown => by(0.0, 1.0),
        NamedKey::ArrowLeft => by(-1.0, 0.0),
        NamedKey::ArrowRight => by(1.0, 0.0),
        NamedKey::PageUp => KeyScroll::Page { is_backwards: true },
        NamedKey::PageDown => KeyScroll::Page {
            is_backwards: false,
        },
        NamedKey::Space => KeyScroll::Page {
            is_backwards: shift,
        },
        NamedKey::Home => KeyScroll::All { is_backwards: true },
        NamedKey::End => KeyScroll::All {
            is_backwards: false,
        },
        _ => return None,
    })
}

fn offset(scroll: Vec2) -> Offset {
    Offset {
        x: scroll.x as f32,
        y: scroll.y as f32,
    }
}

fn metrics(window: &Window, font_scale: f32) -> WindowMetrics {
    let scale = window.scale_factor();
    let size: LogicalSize<f32> = window.inner_size().to_logical(scale);
    WindowMetrics {
        width: size.width,
        height: size.height,
        scale: scale as f32,
        font_scale,
    }
}

impl ApplicationHandler<Wake> for Host<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_none()
            && let Some(script) = &self.script
        {
            self.open = Some(self.open(event_loop, script));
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
                self.open = Some(match self.open.take() {
                    Some(open) => self.reload(open, &script),
                    None => self.open(event_loop, &script),
                });
            }
            (_, None) => {}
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
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                open.resize(self.font_scale)
            }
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
            WindowEvent::RedrawRequested => open.draw(),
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
                open.pointer.move_to(position, &open.tree, &open.runtime);
                open.pointer.update_cursor(&open.window);
                open.drag_text();
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some(menu) = &mut open.menu
                    && menu.move_mouse(None)
                {
                    open.window.request_redraw();
                }
                open.pointer.leave(&open.tree, &open.runtime);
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
            WindowEvent::MouseInput { state, button, .. } => {
                // JavaScript looks up where the pressed view is.
                open.report_scrolling();
                match state {
                    ElementState::Pressed => {
                        if open.press_on_menu(button) {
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
                            && open.tree.press_for_menu(position)
                        {
                            open.open_menu(position);
                        }
                    }
                    ElementState::Released => {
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
                    // The release may never come.
                    open.pointer.cancel(&open.tree, &open.runtime);
                    open.shortcut_keys.clear();
                }
                open.runtime.set_focused(is_focused);
                open.is_focused = is_focused;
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
        let next = self.open.as_ref().and_then(|open| {
            let blink = open.blink.next(Instant::now());
            blink.into_iter().chain(open.frames.next()).min()
        });
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // The window has to go before the event loop it belongs to.
        self.open = None;
    }
}
