//! Shows that JavaScript is stopped at a breakpoint, in front of the app.

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, Point, Rect, RoundedRect, Size, Vec2};
use peniko::{Color, Fill};
use thinpane_runtime::TextContext;
use thinpane_text::{Style, TextLayout};

const FONT_SIZE: f32 = 14.0;
/// Between the sign's edge and its text.
const PADDING: Vec2 = Vec2::new(16.0, 8.0);
/// How far it's from the top.
const MARGIN: f64 = 16.0;

const SHADE: Color = Color::from_rgba8(0, 0, 0, 0x66);
const SIGN: Color = Color::from_rgb8(0x33, 0x33, 0x33);

pub struct Paused {
    text: TextLayout,
}

impl Paused {
    pub fn new(context: &TextContext, font_scale: f32, scale: f64) -> Self {
        let style = Style {
            font_size: FONT_SIZE * font_scale,
            color: Color::WHITE,
            ..Style::default()
        };
        let text = "Paused in the debugger. Click to continue.";
        Self {
            text: context.layout_text(text, style, f32::INFINITY, scale as f32),
        }
    }

    pub fn draw(&self, scene: &mut impl PaintScene, window: Size, transform: Affine) {
        let smooth = AntiAliasing::Enabled;
        let shade = window.to_rect();
        scene.fill(Fill::NonZero, transform, SHADE, None, &shade, smooth);

        let text = Size::new(self.text.width().into(), self.text.height().into());
        let size = text + Size::new(PADDING.x, PADDING.y) * 2.0;
        // On whole pixels, for sharp text.
        let left = ((window.width - size.width) / 2.0).round();
        let sign = Rect::from_origin_size(Point::new(left, MARGIN), size);
        let shape = RoundedRect::from_rect(sign, size.height / 2.0);
        scene.fill(Fill::NonZero, transform, SIGN, None, &shape, smooth);
        let start = sign.origin() + PADDING;
        let transform = transform * Affine::translate(start.to_vec2());
        self.text.draw(scene, transform, None);
    }
}
