use anyrender::{Paint, Scene, recording::GlyphRunCommand, recording::RenderCommand};
use kurbo::Affine;
use peniko::Color;
use text::{Alignment, Bounds, Run, Style, TextContext, TextLayout};

const UNBOUNDED: Bounds = Bounds {
    min_width: 0.0,
    max_width: f32::INFINITY,
    scale: 1.0,
};

fn plain(text: &str) -> Run<'_> {
    Run {
        text,
        style: Style::default(),
    }
}

fn at_most(max_width: f32) -> Bounds {
    Bounds {
        max_width,
        ..UNBOUNDED
    }
}

fn drawn(layout: &TextLayout) -> Vec<GlyphRunCommand> {
    let mut scene = Scene::default();
    layout.draw(&mut scene, Affine::IDENTITY);
    scene
        .commands
        .into_iter()
        .map(|command| match command {
            RenderCommand::GlyphRun(run) => run,
            command => panic!("expected glyphs, got {command:?}"),
        })
        .collect()
}

#[test]
fn wraps_at_the_given_width() {
    let mut context = TextContext::default();
    let runs = [plain("one two three")];
    let one_line = context.layout(&runs, Alignment::Start, UNBOUNDED);
    let max_width = one_line.width() / 2.0;
    let wrapped = context.layout(&runs, Alignment::Start, at_most(max_width));

    assert_eq!(one_line.line_count(), 1);
    assert!(wrapped.line_count() > 1);
    assert!(wrapped.width() <= max_width);
    assert!(wrapped.height() > one_line.height());
}

#[test]
fn fits_in_its_own_width() {
    let mut context = TextContext::default();
    for text in ["one two three", "مرحبا بالعالم", "a", "wide  spaces "] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let runs = [plain(text)];
            let bounds = Bounds { scale, ..UNBOUNDED };
            let natural = context.layout(&runs, Alignment::Center, bounds);
            let exact = Bounds {
                min_width: natural.width(),
                max_width: natural.width(),
                scale,
            };
            let again = context.layout(&runs, Alignment::Center, exact);
            assert_eq!(again.line_count(), 1, "{text} at {scale}");
            assert_eq!(again.width(), natural.width());
            assert_eq!(drawn(&again), drawn(&natural), "{text} at {scale}");
        }
    }
}

#[test]
fn rounds_up_to_physical_pixels() {
    let mut context = TextContext::default();
    let bounds = Bounds {
        scale: 1.5,
        ..UNBOUNDED
    };
    let layout = context.layout(&[plain("abc")], Alignment::Start, bounds);
    for length in [layout.width(), layout.height()] {
        let physical = length * 1.5;
        assert!((physical - physical.round()).abs() < 1e-3, "{length}");
    }
}

#[test]
fn aligns_in_the_final_width() {
    let mut context = TextContext::default();
    let mut first_glyph = |alignment, min_width| {
        let bounds = Bounds {
            min_width,
            ..at_most(200.0)
        };
        let layout = context.layout(&[plain("abc")], alignment, bounds);
        drawn(&layout)[0].glyphs[0].x
    };
    // The width is the text's own, so there's no room to move in.
    assert!(first_glyph(Alignment::End, 0.0) < 1.5);
    assert!(first_glyph(Alignment::End, 200.0) > 150.0);
    assert!(first_glyph(Alignment::Center, 200.0) > 75.0);
    assert_eq!(first_glyph(Alignment::Start, 200.0), 0.0);
}

#[test]
fn draws_each_run_in_its_style() {
    let red = Color::from_rgb8(255, 0, 0);
    let runs = [
        plain("abc"),
        Run {
            text: "de",
            style: Style {
                font_size: 20.0,
                color: red,
                ..Style::default()
            },
        },
    ];
    let layout = TextContext::default().layout(&runs, Alignment::Start, UNBOUNDED);
    assert_eq!(layout.text(), "abcde");

    let [first, second] = &drawn(&layout)[..] else {
        panic!("expected two runs of glyphs");
    };
    assert_eq!((first.glyphs.len(), first.font_size), (3, 14.0));
    assert_eq!(first.brush, Paint::Solid(Color::BLACK));
    assert_eq!((second.glyphs.len(), second.font_size), (2, 20.0));
    assert_eq!(second.brush, Paint::Solid(red));
    assert_eq!(first.glyphs[0].y, second.glyphs[0].y);
    assert!(second.glyphs[0].x > first.glyphs[2].x);
}

#[test]
fn applies_text_styles() {
    let mut context = TextContext::default();
    let mut layout = |style| {
        let run = Run { text: "abc", style };
        context.layout(&[run], Alignment::Start, UNBOUNDED)
    };
    let regular = layout(Style::default());
    let bold = layout(Style {
        font_weight: 700.0,
        ..Style::default()
    });
    let spaced = layout(Style {
        letter_spacing: 5.0,
        ..Style::default()
    });
    let tall = layout(Style {
        line_height: Some(40.0),
        ..Style::default()
    });
    assert_ne!(drawn(&bold), drawn(&regular));
    assert!(spaced.width() >= regular.width() + 9.0);
    assert_eq!(tall.height(), 40.0);
}

#[test]
fn lines_are_as_tall_as_their_text() {
    let mut context = TextContext::default();
    let mut height = |runs: &[(&'static str, f32)]| {
        let runs: Vec<_> = runs
            .iter()
            .map(|&(text, font_size)| Run {
                text,
                style: Style {
                    font_size,
                    ..Style::default()
                },
            })
            .collect();
        context.layout(&runs, Alignment::Start, UNBOUNDED).height()
    };
    let small = height(&[("a", 10.0)]);
    let large = height(&[("a", 100.0)]);
    // Each height is rounded up, so sums of them are up to a pixel off for each.
    let close = |a: f32, b: f32| (a - b).abs() <= 3.0;
    assert!(close(small, large / 10.0), "{small} {large}");
    assert!(close(height(&[("a", 10.0), ("b", 100.0)]), large));
    assert!(close(height(&[("a\n", 100.0), ("b", 10.0)]), large + small));
    // An empty line at the end, or in between, counts.
    assert!(close(height(&[("a\n", 100.0)]), large * 2.0));
    assert!(close(height(&[("a\n\nb", 100.0)]), large * 3.0));
}

#[test]
fn empty_text_has_no_height() {
    let layout = TextContext::default().layout(&[], Alignment::Start, UNBOUNDED);
    assert_eq!((layout.width(), layout.height()), (0.0, 0.0));
    assert!(drawn(&layout).is_empty());
}
