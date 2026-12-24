use std::num::NonZeroUsize;

use anyrender::{Paint, Scene, recording::GlyphRunCommand, recording::RenderCommand};
use kurbo::{Affine, Shape};
use peniko::Color;
use text::{Alignment, Bounds, Ellipsize, Paragraph, Run, Style, TextContext, TextLayout};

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

fn aligned(alignment: Alignment) -> Paragraph {
    Paragraph {
        alignment,
        ..Paragraph::default()
    }
}

fn cut(max_lines: usize, ellipsize: Ellipsize) -> Paragraph {
    Paragraph {
        max_lines: NonZeroUsize::new(max_lines),
        ellipsize,
        ..Paragraph::default()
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
    let one_line = context.layout(&runs, Paragraph::default(), UNBOUNDED);
    let max_width = one_line.width() / 2.0;
    let wrapped = context.layout(&runs, Paragraph::default(), at_most(max_width));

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
            let natural = context.layout(&runs, aligned(Alignment::Center), bounds);
            let exact = Bounds {
                min_width: natural.width(),
                max_width: natural.width(),
                scale,
            };
            let again = context.layout(&runs, aligned(Alignment::Center), exact);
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
    let layout = context.layout(&[plain("abc")], Paragraph::default(), bounds);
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
        let layout = context.layout(&[plain("abc")], aligned(alignment), bounds);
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
    let layout = TextContext::default().layout(&runs, Paragraph::default(), UNBOUNDED);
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
        context.layout(&[run], Paragraph::default(), UNBOUNDED)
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
        context
            .layout(&runs, Paragraph::default(), UNBOUNDED)
            .height()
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
    let layout = TextContext::default().layout(&[], Paragraph::default(), UNBOUNDED);
    assert_eq!((layout.width(), layout.height()), (0.0, 0.0));
    assert!(drawn(&layout).is_empty());
}

#[test]
fn cuts_text_with_too_many_lines() {
    let mut context = TextContext::default();
    let text = "one two three four five six seven eight nine ten";
    let runs = [plain(text)];
    let one_line = context.layout(&runs, Paragraph::default(), UNBOUNDED);
    let bounds = at_most(one_line.width() / 4.0);
    let whole = context.layout(&runs, Paragraph::default(), bounds);
    assert!(whole.line_count() > 3);

    for lines in 1..=3 {
        let mut show = |ellipsize| {
            let layout = context.layout(&runs, cut(lines, ellipsize), bounds);
            assert_eq!(layout.line_count(), lines);
            assert!(layout.width() <= bounds.max_width);
            let height = one_line.height() * lines as f32;
            assert!((layout.height() - height).abs() <= lines as f32);
            layout.text().to_owned()
        };
        let tail = show(Ellipsize::Tail);
        let start = tail.strip_suffix('…').unwrap();
        assert!(text.starts_with(start) && !start.ends_with(' '), "{tail}");

        // The lines before the last are the same.
        let head = show(Ellipsize::Head);
        let (before, end) = head.split_once('…').unwrap();
        assert!(text.starts_with(before) && text.ends_with(end), "{head}");
        assert_eq!(before.is_empty(), lines == 1);
        assert!(end.len() > 3);

        let middle = show(Ellipsize::Middle);
        let (start, end) = middle.split_once('…').unwrap();
        assert!(text.starts_with(start) && text.ends_with(end), "{middle}");
        assert!(start.len() > before.len() && !end.is_empty());

        let clipped = show(Ellipsize::Clip);
        assert!(text.starts_with(&clipped) && clipped.len() > tail.len() - 3);
    }

    // It's whole when it has room for all of its lines.
    let layout = context.layout(&runs, cut(whole.line_count(), Ellipsize::Tail), bounds);
    assert_eq!(layout.text(), text);
    assert_eq!(drawn(&layout), drawn(&whole));
}

#[test]
fn cuts_as_little_as_possible() {
    let mut context = TextContext::default();
    let text = "one two three four";
    let width = context
        .layout(&[plain("one two th…")], Paragraph::default(), UNBOUNDED)
        .width();
    let mut show = |width| {
        let layout = context.layout(&[plain(text)], cut(1, Ellipsize::Tail), at_most(width));
        layout.text().to_owned()
    };
    assert_eq!(show(width), "one two th…");
    assert_eq!(show(width - 1.5), "one two t…");
    // There's no space before the ellipsis.
    assert_eq!(show(width - 15.0), "one two…");
    assert_eq!(show(0.0), "…");
}

#[test]
fn cuts_at_line_breaks() {
    let mut context = TextContext::default();
    let mut show = |text, lines, ellipsize| {
        let layout = context.layout(&[plain(text)], cut(lines, ellipsize), UNBOUNDED);
        assert_eq!(layout.line_count(), lines);
        layout.text().to_owned()
    };
    assert_eq!(show("one\ntwo\nthree", 1, Ellipsize::Tail), "one…");
    assert_eq!(show("one\r\ntwo\nthree", 1, Ellipsize::Tail), "one…");
    assert_eq!(show("one\ntwo\nthree", 2, Ellipsize::Tail), "one\ntwo…");
    assert_eq!(show("one\ntwo\nthree", 1, Ellipsize::Head), "…three");
    assert_eq!(show("one\ntwo\nthree", 2, Ellipsize::Head), "one\n…three");
    assert_eq!(show("one\ntwo\nthree", 1, Ellipsize::Middle), "one…three");
    assert_eq!(show("one\ntwo\nthree", 1, Ellipsize::Clip), "one");
    assert_eq!(show("one\n\ntwo", 2, Ellipsize::Tail), "one\n…");
    // Nothing that can be seen is missing.
    assert_eq!(show("one\n \n", 1, Ellipsize::Tail), "one\n");
}

#[test]
fn keeps_characters_whole_when_cutting() {
    let mut context = TextContext::default();
    // Both are a single character made of many.
    for character in ["👨\u{200d}👩\u{200d}👧", "e\u{301}"] {
        let text = character.repeat(6);
        let one_line = context.layout(&[plain(&text)], Paragraph::default(), UNBOUNDED);
        for ellipsize in [Ellipsize::Tail, Ellipsize::Head, Ellipsize::Middle] {
            for step in 1..12 {
                let bounds = at_most(one_line.width() * step as f32 / 12.0);
                let layout = context.layout(&[plain(&text)], cut(1, ellipsize), bounds);
                let kept = layout.text().replace('…', "");
                assert_eq!(kept.replace(character, ""), "", "{ellipsize:?} {step}");
            }
        }
    }
}

#[test]
fn cuts_the_same_in_its_own_width() {
    let mut context = TextContext::default();
    let texts = [
        "Wave AVATAR to difficult offices, one two three",
        "مرحبا بالعالم مرحبا بالعالم مرحبا بالعالم",
        "one مرحبا two بالعالم three مرحبا four",
        "👋 hello 👨\u{200d}👩\u{200d}👧 world\nand more",
    ];
    for text in texts {
        for ellipsize in [
            Ellipsize::Tail,
            Ellipsize::Head,
            Ellipsize::Middle,
            Ellipsize::Clip,
        ] {
            for (lines, scale) in [(1, 1.0), (2, 1.25), (1, 1.5), (2, 2.0)] {
                for max_width in (20..120).step_by(7) {
                    let paragraph = Paragraph {
                        alignment: Alignment::Center,
                        ..cut(lines, ellipsize)
                    };
                    let bounds = Bounds {
                        scale,
                        ..at_most(max_width as f32)
                    };
                    let layout = context.layout(&[plain(text)], paragraph, bounds);
                    let exact = Bounds {
                        min_width: layout.width(),
                        max_width: layout.width(),
                        scale,
                    };
                    let again = context.layout(&[plain(text)], paragraph, exact);
                    let case = format!("{text} {ellipsize:?} {lines} {max_width}");
                    assert_eq!(again.text(), layout.text(), "{case}");
                    assert_eq!(again.width(), layout.width(), "{case}");
                    assert_eq!(again.height(), layout.height(), "{case}");
                }
            }
        }
    }
}

#[test]
fn an_ellipsis_looks_like_the_text_next_to_it() {
    let mut context = TextContext::default();
    let red = Color::from_rgb8(255, 0, 0);
    let blue = Color::from_rgb8(0, 0, 255);
    let colored = |text, color| Run {
        text,
        style: Style {
            color,
            ..Style::default()
        },
    };
    let runs = [colored("one two ", red), colored("three\nfour", blue)];
    let mut color = |ellipsize, width| {
        let layout = context.layout(&runs, cut(1, ellipsize), at_most(width));
        let ellipsis = layout.text().find('…').unwrap();
        let glyphs = drawn(&layout);
        let mut index = 0;
        glyphs
            .into_iter()
            .find(|run| {
                index += run.glyphs.len();
                index > ellipsis
            })
            .unwrap()
            .brush
    };
    assert_eq!(color(Ellipsize::Tail, 30.0), Paint::Solid(red));
    assert_eq!(color(Ellipsize::Tail, 500.0), Paint::Solid(blue));
    assert_eq!(color(Ellipsize::Head, 500.0), Paint::Solid(blue));
    assert_eq!(color(Ellipsize::Middle, 60.0), Paint::Solid(red));
}

#[test]
fn clips_at_its_edge() {
    let mut context = TextContext::default();
    let layout = context.layout(
        &[plain("one two three")],
        cut(1, Ellipsize::Clip),
        at_most(30.0),
    );
    let mut scene = Scene::default();
    layout.draw(&mut scene, Affine::IDENTITY);
    let [
        RenderCommand::PushClipLayer(clip),
        RenderCommand::GlyphRun(_),
        RenderCommand::PopLayer,
    ] = &scene.commands[..]
    else {
        panic!("expected clipped glyphs, got {:?}", scene.commands);
    };
    let edges = clip.clip.bounding_box();
    assert_eq!((edges.x0, edges.x1), (0.0, 30.0));

    // Text that's read from right to left goes past the left edge.
    let layout = context.layout(
        &[plain("مرحبا بالعالم")],
        cut(1, Ellipsize::Clip),
        at_most(30.0),
    );
    let mut scene = Scene::default();
    layout.draw(&mut scene, Affine::IDENTITY);
    let positions: Vec<_> = scene
        .commands
        .iter()
        .filter_map(|command| match command {
            RenderCommand::GlyphRun(run) => Some(run.glyphs.iter().map(|glyph| glyph.x)),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(positions.iter().any(|x| *x < 0.0), "{positions:?}");
    assert!(positions.iter().all(|x| *x < 30.0), "{positions:?}");
}
