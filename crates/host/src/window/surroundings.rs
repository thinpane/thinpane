//! What's around the app in its window: the shadow, the round corners and the title bar. On
//! Wayland, all of it may be up to us, and then the window's surface is larger than the
//! window. Everywhere else, the system draws what there is.
//!
//! They look like those of libadwaita, GNOME's own.

use anyrender::{
    AntiAliasing, BoxShadowKind, NonUniformRoundedRect, NonUniformRoundedRectRadii, PaintScene,
};
use kurbo::{Affine, BezPath, Rect, Shape, Size, Stroke, Vec2};
use peniko::{BlendMode, Color, Compose, Fill, Mix};
use winit::{dpi::PhysicalSize, window::Window};

use super::default_title_bar;
#[cfg(target_os = "linux")]
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    platform::wayland::WindowExtWayland,
};

/// How far the shadow reaches. It's a whole number of pixels on screens with a scale in
/// quarters.
#[cfg(any(target_os = "linux", test))]
const MARGIN: u32 = 24;

const RADIUS: f64 = 15.0;

/// How large the parts with the round corners are, on whole pixels like the margin.
const CORNER: f64 = 16.0;

/// How far outside the window the mouse can still resize it.
#[cfg(target_os = "linux")]
const GRIP: u32 = 10;

/// Its blur and its spread as in CSS, and how dark it is.
type Shadow = (f64, f64, f32);

const SHADOWS: [Shadow; 3] = [(14.0, 5.0, 0.15), (5.0, 2.0, 0.1), BORDER];

/// Those of windows without the keyboard.
const FAINT_SHADOWS: [Shadow; 2] = [(10.0, 5.0, 0.08), BORDER];

const BORDER: Shadow = (0.0, 1.0, 0.05);

/// All that there is when a side is at the edge of the screen or at another window.
const TILED_BORDER: Shadow = (0.0, 1.0, 0.15);

/// A line inside the window's edge, which can be seen on dark ones.
const OUTLINE: Color = Color::from_rgba8(255, 255, 255, 18);

/// How much larger the surface is than the window, in logical pixels, and the window than the
/// app. There's no shadow on the sides that are at the edge of the screen or at another window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Surroundings {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
    /// How high our title bar is, if there is one.
    title_bar: u32,
    /// Whether the window has the keyboard.
    is_focused: bool,
}

impl Surroundings {
    /// The shadow that a window should have when it's up to us.
    #[cfg(target_os = "linux")]
    pub fn of(window: &dyn Window, is_focused: bool) -> Self {
        let tiled = window.tiled_edges().expect("it's a Wayland window");
        let margin = |is_tiled| if is_tiled { 0 } else { MARGIN };
        Self {
            left: margin(tiled.left),
            top: margin(tiled.top),
            right: margin(tiled.right),
            bottom: margin(tiled.bottom),
            title_bar: 0,
            is_focused,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn of(_: &dyn Window, _: bool) -> Self {
        Self::default()
    }

    /// Adds our title bar.
    pub fn with_title_bar(self) -> Self {
        Self {
            title_bar: default_title_bar::HEIGHT,
            ..self
        }
    }

    /// How high our title bar is.
    pub fn title_bar(self) -> f64 {
        self.title_bar.into()
    }

    /// Makes room for them. The window keeps its size.
    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))]
    pub fn apply(self, window: &dyn Window) {
        #[cfg(target_os = "linux")]
        {
            window.set_content_margin(self.left, self.top, self.right, self.bottom);
            window.set_transparent(self.has_shadow());
        }
    }

    /// Lets the mouse and fingers through where there's only the shadow. Has to be called
    /// when the window's size has changed.
    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))]
    pub fn let_through(self, window: &dyn Window, size: Size) {
        #[cfg(target_os = "linux")]
        {
            let grip = |margin: u32| margin.min(GRIP) as i32;
            let (left, top) = (grip(self.left), grip(self.top));
            let position = LogicalPosition::new(self.left as i32 - left, self.top as i32 - top);
            let size = LogicalSize::new(
                size.width.ceil() as i32 + left + grip(self.right),
                (size.height + self.title_bar()).ceil() as i32 + top + grip(self.bottom),
            );
            let region = self.has_shadow().then_some((position, size));
            window.set_input_region(region);
        }
    }

    fn has_shadow(self) -> bool {
        [self.left, self.top, self.right, self.bottom] != [0; 4]
    }

    /// Whether a side is at the edge of the screen or at another window.
    fn is_tiled(self) -> bool {
        [self.left, self.top, self.right, self.bottom].contains(&0)
    }

    fn shadows(self) -> &'static [Shadow] {
        if self.is_tiled() {
            &[TILED_BORDER]
        } else if self.is_focused {
            &SHADOWS
        } else {
            &FAINT_SHADOWS
        }
    }

    /// Where the app is in the window's surface, in logical pixels.
    pub fn origin(self) -> Vec2 {
        Vec2::new(self.left.into(), (self.top + self.title_bar).into())
    }

    /// The same in physical pixels, which are whole ones for sharp edges.
    pub fn physical_origin(self, scale: f64) -> Vec2 {
        (self.origin() * scale).round()
    }

    /// How large the app is in the window, in logical pixels.
    pub fn app_size(self, surface: PhysicalSize<u32>, scale: f64) -> Size {
        let end = (Vec2::new(self.right.into(), self.bottom.into()) * scale).round();
        let taken = self.physical_origin(scale) + end;
        Size::new(
            (f64::from(surface.width) - taken.x).max(0.0) / scale,
            (f64::from(surface.height) - taken.y).max(0.0) / scale,
        )
    }

    /// Draws them, except for the title bar, then the window's background, and with `draw` what's
    /// in the window. `size` is the app's. The surface has to be transparent.
    pub fn draw<S: PaintScene>(
        self,
        scene: &mut S,
        size: Size,
        transform: Affine,
        background: Color,
        draw: impl FnOnce(&mut S),
    ) {
        let area = Rect::new(0.0, -self.title_bar(), size.width, size.height);
        let smooth = AntiAliasing::Enabled;
        if !self.has_shadow() {
            scene.fill(Fill::NonZero, transform, background, None, &area, smooth);
            draw(scene);
            return;
        }
        let radius = if self.is_tiled() { 0.0 } else { RADIUS };
        let shape = rounded(area, radius);
        self.draw_around(scene, &shape, transform);
        scene.push_clip_layer(Fill::NonZero, transform, &area);
        scene.fill(Fill::NonZero, transform, background, None, &area, smooth);
        draw(scene);
        scene.pop_layer();
        if self.is_tiled() {
            return;
        }
        let line = rounded(area.inset(-0.5), RADIUS - 0.5);
        scene.stroke(&Stroke::new(1.0), transform, OUTLINE, None, &line, smooth);

        // Clipping to the round shape instead would mix the colors of all views on top of
        // each other at its smooth edge.
        let mut outside: BezPath = area.to_path(0.1);
        outside.extend(shape.path_elements(0.1));
        let (right, bottom) = (area.x1 - CORNER, area.y1 - CORNER);
        for origin in [
            (area.x0, area.y0),
            (right, area.y0),
            (area.x0, bottom),
            (right, bottom),
        ] {
            let part = Rect::from_origin_size(origin, Size::new(CORNER, CORNER));
            let push = |scene: &mut S, compose| {
                let blend = BlendMode::new(Mix::Normal, compose);
                scene.push_layer(Fill::NonZero, blend, 1.0, transform, &part, None, None);
            };
            push(scene, Compose::DestOut);
            let black = Color::BLACK;
            scene.fill(Fill::EvenOdd, transform, black, None, &outside, smooth);
            scene.pop_layer();
            push(scene, Compose::DestOver);
            draw_shadows(self.shadows(), scene, &shape, transform);
            scene.pop_layer();
        }
    }

    /// Draws the shadow only where the window doesn't cover it. Under a large window, it would
    /// take the GPU longer than the rest of the frame.
    fn draw_around(
        self,
        scene: &mut impl PaintScene,
        shape: &NonUniformRoundedRect,
        transform: Affine,
    ) {
        let window = shape.rect;
        let left = window.x0 - f64::from(self.left);
        let top = window.y0 - f64::from(self.top);
        let right = window.x1 + f64::from(self.right);
        let bottom = window.y1 + f64::from(self.bottom);
        for part in [
            Rect::new(left, top, right, window.y0),
            Rect::new(left, window.y0, window.x0, window.y1),
            Rect::new(window.x1, window.y0, right, window.y1),
            Rect::new(left, window.y1, right, bottom),
        ] {
            if !part.is_zero_area() {
                scene.push_clip_layer(Fill::NonZero, transform, &part);
                draw_shadows(self.shadows(), scene, shape, transform);
                scene.pop_layer();
            }
        }
    }
}

fn rounded(area: Rect, radius: f64) -> NonUniformRoundedRect {
    let corner = Vec2::new(radius, radius);
    let radii = NonUniformRoundedRectRadii {
        top_left: corner,
        top_right: corner,
        bottom_right: corner,
        bottom_left: corner,
    };
    NonUniformRoundedRect::new(area, radii)
}

fn draw_shadows(
    shadows: &[Shadow],
    scene: &mut impl PaintScene,
    shape: &NonUniformRoundedRect,
    transform: Affine,
) {
    for (blur, spread, alpha) in shadows.iter().copied() {
        scene.draw_box_shadow(
            transform,
            shape,
            Vec2::ZERO,
            spread,
            // As CSS defines it.
            blur / 2.0,
            Color::BLACK.with_alpha(alpha),
            BoxShadowKind::OutsetUnclipped,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_the_app_its_size() {
        let all = Surroundings {
            left: MARGIN,
            top: MARGIN,
            right: MARGIN,
            bottom: MARGIN,
            title_bar: 32,
            is_focused: true,
        };
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let physical = |logical: f64| (logical * scale) as u32;
            let surface = PhysicalSize::new(physical(248.0), physical(180.0));
            assert_eq!(all.app_size(surface, scale), Size::new(200.0, 100.0));
        }
        let none = Surroundings::default();
        let surface = PhysicalSize::new(300, 150);
        assert_eq!(none.app_size(surface, 1.5), Size::new(200.0, 100.0));
    }
}
