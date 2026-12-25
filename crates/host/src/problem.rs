//! Shows why an app in development mode doesn't run. `LogBox` can't, as it's a part of
//! the app's script.

use anyrender::{AntiAliasing, PaintScene};
use kurbo::{Affine, Size};
use peniko::{Color, Fill};
use runtime::TextContext;
use text::Style;

const MARGIN: f64 = 24.0;
const TITLE_SIZE: f32 = 20.0;
const FONT_SIZE: f32 = 13.0;

// The same as in `LogBox`.
const BACKGROUND: Color = Color::from_rgb8(0x33, 0x33, 0x33);
const TITLE: Color = Color::from_rgb8(0xf3, 0x53, 0x69);

pub fn draw(
    message: &str,
    context: &TextContext,
    scene: &mut impl PaintScene,
    size: Size,
    scale: f64,
    font_scale: f32,
) {
    let transform = Affine::scale(scale);
    let area = size.to_rect();
    let smooth = AntiAliasing::Enabled;
    scene.fill(Fill::NonZero, transform, BACKGROUND, None, &area, smooth);

    let title = Style {
        font_size: TITLE_SIZE * font_scale,
        font_weight: 700.0,
        color: TITLE,
        ..Style::default()
    };
    let text = Style {
        font_family: Some("monospace"),
        font_size: FONT_SIZE * font_scale,
        color: Color::WHITE,
        ..Style::default()
    };
    let mut y = MARGIN;
    for (text, style) in [("The app can't start", title), (message, text)] {
        let width = (size.width - 2.0 * MARGIN).max(0.0);
        let layout = context.layout_text(text, style, width as f32, scale as f32);
        let transform = transform * Affine::translate((MARGIN, y));
        layout.draw(scene, transform, None);
        y += f64::from(layout.height()) + MARGIN / 2.0;
    }
}
