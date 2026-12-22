use std::sync::Arc;

use anyrender::{PaintScene, WindowRenderer};
use anyrender_vello_gpu::VelloGpuWindowRenderer;
use kurbo::{Affine, Size};
use winit::{
    application::ApplicationHandler,
    error::EventLoopError,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

/// What a window shows.
pub trait Content {
    /// Draws the whole window. `size` is in logical pixels, and `transform`
    /// turns those into the window's physical pixels.
    fn draw(&mut self, scene: &mut impl PaintScene, size: Size, transform: Affine);
}

/// Opens a window and runs until it's closed.
pub fn run(title: &str, content: impl Content) -> Result<(), EventLoopError> {
    // The event loop sleeps until there's an event, and a frame is drawn only
    // when one was requested.
    EventLoop::new()?.run_app(&mut App {
        title,
        content,
        open: None,
    })
}

struct App<'a, C> {
    title: &'a str,
    content: C,
    open: Option<OpenWindow>,
}

struct OpenWindow {
    window: Arc<Window>,
    renderer: VelloGpuWindowRenderer,
}

impl OpenWindow {
    fn new(event_loop: &ActiveEventLoop, title: &str) -> Self {
        let window = event_loop
            .create_window(Window::default_attributes().with_title(title))
            .expect("failed to create a window");
        let window = Arc::new(window);
        let size = window.inner_size();
        let mut renderer = VelloGpuWindowRenderer::new();
        // On desktop this finishes before returning.
        renderer.resume(window.clone(), size.width, size.height, || {});
        assert!(renderer.complete_resume(), "the renderer didn't start");
        window.request_redraw();
        Self { window, renderer }
    }

    fn draw(&mut self, content: &mut impl Content) {
        let size = self.window.inner_size();
        // A minimized window on Windows has no size, and nothing to draw to.
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.renderer.set_size(size.width, size.height);
        let scale = self.window.scale_factor();
        let size = size.to_logical(scale);
        self.window.pre_present_notify();
        self.renderer.render(|scene| {
            content.draw(
                scene,
                Size::new(size.width, size.height),
                Affine::scale(scale),
            );
        });
    }
}

impl<C: Content> ApplicationHandler for App<'_, C> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_none() {
            self.open = Some(OpenWindow::new(event_loop, self.title));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // Frames aren't drawn while the window is hidden, so one is needed
            // when it shows again.
            WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Occluded(false) => open.window.request_redraw(),
            WindowEvent::RedrawRequested => open.draw(&mut self.content),
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // The window has to go before the event loop it belongs to.
        self.open = None;
    }
}
