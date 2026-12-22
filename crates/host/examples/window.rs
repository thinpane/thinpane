//! A window with a rectangle and some text.

use anyrender::{AntiAliasing, PaintScene};
use host::{Content, TextContext, draw_text};
use kurbo::{Affine, Rect, Size};
use peniko::{Color, Fill};

const MARGIN: f64 = 32.0;
const PADDING: f64 = 24.0;
const TEXT: &str = "Hello from Thinpane. Parley lays out this text and Vello GPU draws it. \
    Resize the window to wrap it again: Привет, こんにちは, مرحبا 👋";

#[derive(Default)]
struct Demo {
    text: TextContext,
}

impl Content for Demo {
    fn draw(&mut self, scene: &mut impl PaintScene, size: Size, transform: Affine) {
        let width = (size.width - 2.0 * (MARGIN + PADDING)).max(0.0);
        let layout = self
            .text
            .layout(TEXT, 20.0, Color::WHITE, Some(width as f32));
        let rect = Rect::new(
            MARGIN,
            MARGIN,
            size.width - MARGIN,
            MARGIN + 2.0 * PADDING + f64::from(layout.height()),
        );
        scene.fill(
            Fill::NonZero,
            transform,
            Color::from_rgb8(0x1f, 0x6f, 0xeb),
            None,
            &rect.to_rounded_rect(16.0),
            AntiAliasing::Enabled,
        );
        let origin = (MARGIN + PADDING, MARGIN + PADDING);
        draw_text(scene, &layout, transform * Affine::translate(origin));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    host::run("Thinpane", Demo::default())?;
    Ok(())
}
