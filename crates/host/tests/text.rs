use anyrender::{Paint, recording::RenderCommand};
use host::{TextContext, draw_text};
use kurbo::Affine;
use peniko::Color;

#[test]
fn wraps_at_the_given_width() {
    let mut text = TextContext::default();
    let one_line = text.layout("one two three", 16.0, Color::BLACK, None);
    let max_width = one_line.width() / 2.0;
    let wrapped = text.layout("one two three", 16.0, Color::BLACK, Some(max_width));

    assert_eq!(one_line.len(), 1);
    assert!(wrapped.len() > 1);
    assert!(wrapped.width() <= max_width);
    assert!(wrapped.height() > one_line.height());
}

#[test]
fn draws_the_glyphs_of_the_layout() {
    let color = Color::from_rgb8(10, 20, 30);
    let transform = Affine::translate((5.0, 7.0));
    let layout = TextContext::default().layout("abc", 16.0, color, None);
    let mut scene = anyrender::Scene::default();
    draw_text(&mut scene, &layout, transform);

    let [RenderCommand::GlyphRun(run)] = &scene.commands[..] else {
        panic!("expected one run of glyphs, got {:?}", scene.commands);
    };
    assert_eq!(run.glyphs.len(), 3);
    assert_eq!(run.font_size, 16.0);
    assert_eq!(run.transform, transform);
    assert_eq!(run.brush, Paint::Solid(color));
    assert!(run.glyphs.iter().all(|glyph| glyph.y == run.glyphs[0].y));
    assert!(run.glyphs.is_sorted_by(|a, b| a.x < b.x));
}
