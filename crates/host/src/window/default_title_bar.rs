//! The title bar of windows that would have none, as neither the app nor the system draws one.
//! GNOME doesn't on Wayland.

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, BezPath, Cap, Circle, Point, Rect, Shape, Size, Stroke, Vec2};
use peniko::{Color, Fill};
use runtime::{ColorScheme, TextContext};
use text::{Style, TextLayout};
use winit::{dpi::LogicalSize, event::MouseButton, window::Window};

use super::{OpenWindow, WindowShape};
use crate::{
    delegate::Wake,
    input::{Clicks, DOUBLE_CLICK_DISTANCE, DRAG_DISTANCE, Frame},
};

/// In logical pixels. It's a whole number of physical ones on screens with a scale in quarters.
pub const HEIGHT: u32 = 32;

const FONT_SIZE: f32 = 13.0;

/// Of a button's circle.
const RADIUS: f64 = 10.0;

/// From one button to the next.
const DISTANCE: f64 = 28.0;

/// From the center of the last button to the edge of the window.
const MARGIN: f64 = HEIGHT as f64 / 2.0;

/// How thick the lines of the icons are.
const LINE: f64 = 1.5;

/// From left to right.
const BUTTONS: [Button; 3] = [Button::Minimize, Button::Maximize, Button::Close];

struct Colors {
    bar: Color,
    unfocused_bar: Color,
    text: Color,
}

const LIGHT: Colors = Colors {
    bar: Color::from_rgb8(0xeb, 0xeb, 0xed),
    unfocused_bar: Color::from_rgb8(0xf6, 0xf6, 0xf7),
    text: Color::from_rgb8(0x32, 0x32, 0x36),
};

const DARK: Colors = Colors {
    bar: Color::from_rgb8(0x2e, 0x2e, 0x32),
    unfocused_bar: Color::from_rgb8(0x24, 0x24, 0x28),
    text: Color::WHITE,
};

/// How much of the text's color there is when the window doesn't have the keyboard.
const UNFOCUSED_OPACITY: f32 = 0.5;

/// The same for a button's circle.
const CIRCLE_OPACITY: f32 = 0.1;
const HOVERED_OPACITY: f32 = 0.17;
const PRESSED_OPACITY: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

/// What the main mouse button is held on.
enum Pressed {
    Button(Button),
    /// Anywhere else on it.
    Bar(Point),
}

/// How it looks now.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    /// The window's.
    pub width: f64,
    pub is_dark: bool,
    pub is_focused: bool,
    pub is_maximized: bool,
    /// How much larger than usual the user wants text.
    pub font_scale: f32,
    /// How many physical pixels a logical one is.
    pub scale: f64,
}

/// All of its positions are the app's, which starts below it.
#[derive(Default)]
pub struct DefaultTitleBar {
    drawn: Option<(Look, TextLayout)>,
    /// What's under the mouse.
    hovered: Option<Button>,
    pressed: Option<Pressed>,
    clicks: Clicks,
}

/// Makes a window that was just made larger by the title bar.
pub fn make_room(window: &Window, shape: WindowShape) {
    let height = HEIGHT as f32;
    let asked = LogicalSize::new(shape.width, shape.height);
    let size: LogicalSize<f32> = window.inner_size().to_logical(window.scale_factor());
    // Otherwise the system has chosen it.
    if size.cast::<u32>() == asked.cast::<u32>() {
        let size = LogicalSize::new(shape.width, shape.height + height);
        let _ = window.request_inner_size(size);
    }
    let min_size = LogicalSize::new(shape.min_width, shape.min_height + height);
    window.set_min_inner_size(Some(min_size));
}

impl DefaultTitleBar {
    /// Has to be called before it's drawn.
    pub fn update(&mut self, title: &str, look: Look, context: &TextContext) {
        let is_same = |(last, text): &(Look, TextLayout)| *last == look && text.text() == title;
        if self.drawn.as_ref().is_some_and(is_same) {
            return;
        }
        let style = Style {
            font_size: FONT_SIZE * look.font_scale,
            font_weight: 700.0,
            color: look.text_color(),
            ..Style::default()
        };
        // It's in the middle of the window, so it has as much space on the left.
        let buttons = MARGIN + DISTANCE * BUTTONS.len() as f64;
        let width = (look.width - 2.0 * buttons).max(0.0);
        let text = context.layout_title(title, style, width as f32, look.scale as f32);
        self.drawn = Some((look, text));
    }

    pub fn draw(&self, scene: &mut impl PaintScene, transform: Affine) {
        let Some((look, title)) = &self.drawn else {
            return;
        };
        let smooth = AntiAliasing::Enabled;
        let height = f64::from(HEIGHT);
        let bar = Rect::new(0.0, -height, look.width, 0.0);
        let colors = look.colors();
        let color = if look.is_focused {
            colors.bar
        } else {
            colors.unfocused_bar
        };
        scene.push_clip_layer(Fill::NonZero, transform, &bar);
        scene.fill(Fill::NonZero, transform, color, None, &bar, smooth);

        let size = Size::new(title.width().into(), title.height().into());
        let space = bar.size() - size;
        // On whole physical pixels, for sharp text.
        let start = Vec2::new(space.width, space.height) / 2.0 - Vec2::new(0.0, height);
        let start = (start * look.scale).round() / look.scale;
        title.draw(scene, transform * Affine::translate(start), None);

        for button in BUTTONS {
            let center = center(button, look.width);
            let is_hovered = self.hovered == Some(button);
            let opacity = match self.pressed {
                Some(Pressed::Button(pressed)) if pressed == button && is_hovered => {
                    PRESSED_OPACITY
                }
                None if is_hovered => HOVERED_OPACITY,
                _ => CIRCLE_OPACITY,
            };
            let color = look.text_color();
            let circle = Circle::new(center, RADIUS);
            let transparent = color.multiply_alpha(opacity);
            scene.fill(Fill::NonZero, transform, transparent, None, &circle, smooth);
            let line = Stroke::new(LINE).with_caps(Cap::Round);
            let transform = transform * Affine::translate(center.to_vec2());
            let icon = icon(button, look.is_maximized);
            scene.stroke(&line, transform, color, None, &icon, smooth);
        }
        scene.pop_layer();
    }

    /// Whether the main mouse button is held on it.
    pub fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    /// Lets go of it without doing anything.
    pub fn cancel(&mut self) {
        self.pressed = None;
    }

    /// The mouse is somewhere else now. Returns whether that looks different.
    pub fn leave(&mut self) -> bool {
        self.pressed = None;
        self.hovered.take().is_some()
    }
}

impl Look {
    fn colors(&self) -> &'static Colors {
        if self.is_dark { &DARK } else { &LIGHT }
    }

    fn text_color(&self) -> Color {
        let opacity = if self.is_focused {
            1.0
        } else {
            UNFOCUSED_OPACITY
        };
        self.colors().text.multiply_alpha(opacity)
    }
}

fn center(button: Button, width: f64) -> Point {
    let after = BUTTONS.iter().rev().position(|other| *other == button);
    let after = after.unwrap_or_default() as f64;
    Point::new(width - MARGIN - after * DISTANCE, -f64::from(HEIGHT) / 2.0)
}

/// The one at a position on the title bar. They reach up to each other and to the edges of the
/// window, where they're easy to find.
fn button_at(position: Point, width: f64) -> Option<Button> {
    let mut buttons = BUTTONS.into_iter().rev();
    buttons.find(|button| position.x >= center(*button, width).x - DISTANCE / 2.0)
}

/// Its lines, around its center.
fn icon(button: Button, is_maximized: bool) -> BezPath {
    let mut path = BezPath::new();
    let mut line = |points: &[(f64, f64)]| {
        path.move_to(points[0]);
        for point in &points[1..] {
            path.line_to(*point);
        }
    };
    match button {
        Button::Minimize => line(&[(-3.5, 3.0), (3.5, 3.0)]),
        // One in front of another.
        Button::Maximize if is_maximized => {
            line(&[(-1.5, -3.5), (3.5, -3.5), (3.5, 1.5)]);
            path.extend(Rect::new(-3.5, -1.0, 1.0, 3.5).path_elements(0.1));
        }
        Button::Maximize => path.extend(Rect::new(-3.5, -3.5, 3.5, 3.5).path_elements(0.1)),
        Button::Close => {
            line(&[(-3.5, -3.5), (3.5, 3.5)]);
            line(&[(3.5, -3.5), (-3.5, 3.5)]);
        }
    }
    path
}

impl OpenWindow {
    /// Has to be called when the window is about to be drawn.
    pub(super) fn update_default_title_bar(&mut self) {
        let look = Look {
            width: self.size().width,
            is_dark: self.color_scheme == ColorScheme::Dark,
            is_focused: self.is_focused,
            is_maximized: self.window.is_maximized(),
            font_scale: self.metrics.font_scale,
            scale: self.window.scale_factor(),
        };
        self.title_bar
            .update(&self.title, look, self.runtime.text());
    }

    /// Has to be called when the mouse moved, or when the window has changed.
    pub(super) fn hover_default_title_bar(&mut self) {
        let width = self.size().width;
        let is_on_bar = self.pointer.frame() == Some(Frame::TitleBar);
        let position = self.pointer.position();
        let hovered = position
            // While it's held, the mouse can be anywhere.
            .filter(|position| is_on_bar && position.y < 0.0)
            .and_then(|position| button_at(position, width));
        if self.title_bar.hovered != hovered {
            self.title_bar.hovered = hovered;
            self.window.request_redraw();
        }
    }

    /// Returns whether the mouse button is for the title bar.
    pub(super) fn press_default_title_bar(&mut self, button: MouseButton) -> bool {
        let Some(position) = self.pointer.position().filter(|_| self.is_on_title_bar()) else {
            return false;
        };
        let pressed = button_at(position, self.size().width);
        match (button, pressed) {
            (MouseButton::Left, Some(pressed)) => {
                self.title_bar.pressed = Some(Pressed::Button(pressed));
                self.window.request_redraw();
            }
            (MouseButton::Left, None) => {
                let count = self.title_bar.clicks.add(position, DOUBLE_CLICK_DISTANCE);
                if count.is_multiple_of(2) {
                    self.window.set_maximized(!self.window.is_maximized());
                } else {
                    self.title_bar.pressed = Some(Pressed::Bar(position));
                }
            }
            (MouseButton::Right, None) => self.show_window_menu(),
            _ => {}
        }
        true
    }

    /// Has to be called when the mouse moved. From then on, the system moves the window.
    pub(super) fn drag_default_title_bar(&mut self) {
        if let (Some(Pressed::Bar(start)), Some(position)) =
            (&self.title_bar.pressed, self.pointer.position())
            && start.distance(position) >= DRAG_DISTANCE
        {
            // The system keeps the release for itself.
            self.title_bar.cancel();
            if let Err(error) = self.window.drag_window() {
                eprintln!("failed to move the window: {error}");
            }
        }
    }

    /// Returns whether the main mouse button was held on the title bar.
    pub(super) fn release_default_title_bar(&mut self) -> bool {
        let Some(pressed) = self.title_bar.pressed.take() else {
            return false;
        };
        let hovered = self.title_bar.hovered;
        if let Pressed::Button(button) = pressed
            && hovered == Some(button)
        {
            match button {
                Button::Minimize => self.window.set_minimized(true),
                Button::Maximize => self.window.set_maximized(!self.window.is_maximized()),
                Button::Close => {
                    let _ = self.proxy.send_event(Wake::CloseRequested(self.root()));
                }
            }
        }
        // It may be somewhere else by now.
        if let Some(position) = self.pointer.position() {
            self.move_mouse(position);
        }
        self.window.request_redraw();
        true
    }

    /// Whether the mouse is on our title bar, or held on it.
    pub(super) fn is_on_title_bar(&self) -> bool {
        self.pointer.frame() == Some(Frame::TitleBar)
    }
}
