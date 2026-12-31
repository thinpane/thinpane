use std::{io::ErrorKind, num::NonZeroUsize, path::Path};

use anyrender::{Paint, Scene, recording::GlyphRunCommand, recording::RenderCommand};
use kurbo::{Affine, Point, Rect, Shape, Size, Vec2};
use peniko::Color;
use thinpane_text::{
    Alignment, BaseDirection, Bounds, Decoration, Ellipsize, FontFile, LineBreak, LineStyle,
    Paragraph, Run, Shadow, Style, TextContext, TextLayout, Transform, VerticalAlignment,
};

const UNBOUNDED: Bounds = Bounds {
    min_width: 0.0,
    max_width: f32::INFINITY,
    min_height: 0.0,
    max_height: f32::INFINITY,
    scale: 1.0,
};

fn plain(text: &str) -> Run<'_> {
    Run::text(text, Style::default())
}

/// With a font for `arabic`, as systems may have none. It only has the letters used here.
fn with_arabic() -> TextContext {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts/NotoSansArabic.ttf");
    TextContext::new(&[FontFile::load(&path).unwrap()])
}

fn arabic(text: &str) -> Run<'_> {
    let style = Style {
        font_family: Some("NotoSansArabic"),
        ..Style::default()
    };
    Run::text(text, style)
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
    layout.draw(&mut scene, Affine::IDENTITY, None);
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
                ..UNBOUNDED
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
        Run::text(
            "de",
            Style {
                font_size: 20.0,
                color: red,
                ..Style::default()
            },
        ),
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
        let run = Run::text("abc", style);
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
            .map(|&(text, font_size)| {
                Run::text(
                    text,
                    Style {
                        font_size,
                        ..Style::default()
                    },
                )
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
    let mut context = with_arabic();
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
                    let layout = context.layout(&[arabic(text)], paragraph, bounds);
                    let exact = Bounds {
                        min_width: layout.width(),
                        max_width: layout.width(),
                        scale,
                        ..UNBOUNDED
                    };
                    let again = context.layout(&[arabic(text)], paragraph, exact);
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
fn keeps_letters_that_make_a_line_narrower() {
    let mut context = with_arabic();
    let mut width = |text| {
        context
            .layout(&[arabic(text)], Paragraph::default(), UNBOUNDED)
            .width()
    };
    // A letter is wider at the end of a word than joined to the next one.
    let longer = width("مرحبا با…بالعالم");
    assert!(longer < width("مرحبا ب…بالعالم"));

    let text = "مرحبا بالعالم مرحبا بالعالم مرحبا بالعالم";
    let layout = context.layout(&[arabic(text)], cut(1, Ellipsize::Middle), at_most(longer));
    assert_eq!(layout.text(), "مرحبا با…بالعالم");
}

#[test]
fn an_ellipsis_looks_like_the_text_next_to_it() {
    let mut context = TextContext::default();
    let red = Color::from_rgb8(255, 0, 0);
    let blue = Color::from_rgb8(0, 0, 255);
    let colored = |text, color| {
        Run::text(
            text,
            Style {
                color,
                ..Style::default()
            },
        )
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
    layout.draw(&mut scene, Affine::IDENTITY, None);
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
    layout.draw(&mut scene, Affine::IDENTITY, None);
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

const RED: Color = Color::from_rgb8(255, 0, 0);

fn commands(layout: &TextLayout) -> Vec<RenderCommand> {
    let mut scene = Scene::default();
    layout.draw(&mut scene, Affine::IDENTITY, None);
    scene.commands
}

/// The color and the outline of everything that's filled.
fn filled(layout: &TextLayout) -> Vec<(Color, Rect)> {
    commands(layout)
        .iter()
        .filter_map(|command| match command {
            RenderCommand::Fill(fill) => {
                let Paint::Solid(color) = fill.brush else {
                    panic!("expected a color, got {:?}", fill.brush);
                };
                Some((color, fill.shape.bounding_box()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn changes_the_case() {
    let mut context = TextContext::default();
    let mut show = |texts: &[&'static str], transform| {
        let runs: Vec<_> = texts
            .iter()
            .map(|text| {
                Run::text(
                    text,
                    Style {
                        transform,
                        ..Style::default()
                    },
                )
            })
            .collect();
        let layout = context.layout(&runs, Paragraph::default(), UNBOUNDED);
        layout.text().to_owned()
    };
    assert_eq!(show(&["Straße été"], Transform::Uppercase), "STRASSE ÉTÉ");
    assert_eq!(show(&["ΟΔΟΣ Été"], Transform::Lowercase), "οδος été");
    assert_eq!(
        show(
            &["it can't be well-known: 3rd (éa) McD"],
            Transform::Capitalize
        ),
        "It Can't Be Well-Known: 3rd (Éa) McD"
    );
    // A word can go on in the next run.
    assert_eq!(
        show(&["one t", "wo", " three"], Transform::Capitalize),
        "One Two Three"
    );
}

#[test]
fn draws_lines_with_text() {
    let mut context = TextContext::default();
    let mut lines = |underline, strikethrough, style| {
        let run = Run::text(
            "one two three",
            Style {
                font_size: 40.0,
                decoration: Some(Decoration {
                    underline,
                    strikethrough,
                    style,
                    color: RED,
                }),
                ..Style::default()
            },
        );
        let layout = context.layout(&[run], Paragraph::default(), UNBOUNDED);
        let kinds: Vec<_> = commands(&layout)
            .iter()
            .map(|command| match command {
                RenderCommand::Fill(_) => "fill",
                RenderCommand::Stroke(_) => "stroke",
                RenderCommand::GlyphRun(_) => "glyphs",
                _ => "other",
            })
            .collect();
        (kinds, filled(&layout), layout)
    };

    // Lines go under the letters or over them.
    let (kinds, fills, layout) = lines(true, true, LineStyle::Solid);
    assert_eq!(kinds, ["fill", "glyphs", "fill"]);
    let baseline = drawn_glyphs(&layout)[0].glyphs[0].y.into();
    let [(under_color, under), (_, through)] = fills[..] else {
        panic!("{fills:?}");
    };
    assert_eq!(under_color, RED);
    assert!(under.y0 > baseline && through.y1 < baseline);
    assert!(through.y0 > baseline - 40.0);
    for line in [under, through] {
        assert_eq!(line.x0, 0.0);
        assert!((line.x1 - f64::from(layout.width())).abs() < 1.5);
        // On whole pixels, so that it's sharp.
        assert_eq!((line.y0.fract(), line.y1.fract()), (0.0, 0.0));
    }

    for style in [LineStyle::Double, LineStyle::Dotted, LineStyle::Dashed] {
        let (kinds, fills, layout) = lines(true, false, style);
        assert_eq!(kinds, ["fill", "glyphs"], "{style:?}");
        let (_, line) = fills[0];
        assert!(line.x0.abs() < 1.0, "{style:?}");
        assert!(
            (line.x1 - f64::from(layout.width())).abs() < 2.0,
            "{style:?}"
        );
    }
    assert_eq!(lines(true, false, LineStyle::Wavy).0, ["stroke", "glyphs"]);
}

fn drawn_glyphs(layout: &TextLayout) -> Vec<GlyphRunCommand> {
    commands(layout)
        .into_iter()
        .filter_map(|command| match command {
            RenderCommand::GlyphRun(run) => Some(run),
            _ => None,
        })
        .collect()
}

#[test]
fn fills_the_line_behind_text() {
    let mut context = TextContext::default();
    let highlighted = |text, font_size| {
        Run::text(
            text,
            Style {
                font_size,
                background: Some(RED),
                ..Style::default()
            },
        )
    };
    let runs = [
        plain("one "),
        highlighted("two ", 14.0),
        highlighted("three", 28.0),
    ];
    let layout = context.layout(&runs, Paragraph::default(), UNBOUNDED);
    let start = context
        .layout(&runs[..1], Paragraph::default(), UNBOUNDED)
        .width();
    let [(color, area)] = filled(&layout)[..] else {
        panic!("expected one background, got {:?}", filled(&layout));
    };
    assert_eq!(color, RED);
    assert!((area.x0 - f64::from(start)).abs() < 6.0 && area.x0 > 0.0);
    assert!((area.y0, (area.y1 - f64::from(layout.height())).abs() <= 1.0) == (0.0, true));

    // It leaves nothing between lines, and leaves out the space where they wrap.
    let runs = [highlighted("aaaa aaaa", 14.0)];
    let word = context
        .layout(&[plain("aaaa")], Paragraph::default(), UNBOUNDED)
        .width();
    let layout = context.layout(&runs, Paragraph::default(), at_most(word + 2.0));
    let [(_, first), (_, second)] = filled(&layout)[..] else {
        panic!("expected two backgrounds, got {:?}", filled(&layout));
    };
    assert_eq!(first.y1, second.y0);
    assert!(first.x1 <= f64::from(word));
}

#[test]
fn draws_shadows_behind_all_text() {
    let run = Run::text(
        "one\ntwo",
        Style {
            shadow: Some(Shadow {
                color: RED,
                offset: Vec2::new(100.0, 0.0),
                radius: 4.0,
            }),
            ..Style::default()
        },
    );
    let layout = TextContext::default().layout(&[run], Paragraph::default(), UNBOUNDED);
    let offsets: Vec<_> = drawn_glyphs(&layout)
        .iter()
        .map(|run| run.transform.translation().x)
        .collect();
    assert_eq!(offsets, [100.0, 100.0, 0.0, 0.0]);
    // It has to be drawn again when the text goes away.
    assert!(layout.bounds().x1 >= 100.0 + f64::from(layout.width()));
}

#[test]
fn uses_font_features() {
    let mut context = TextContext::default();
    let mut layout = |font_features| {
        let run = Run::text(
            "AV To",
            Style {
                font_size: 100.0,
                font_features,
                ..Style::default()
            },
        );
        context
            .layout(&[run], Paragraph::default(), UNBOUNDED)
            .width()
    };
    assert!(layout("\"kern\" 0") > layout(""));
}

#[test]
fn finds_the_run_at_a_point() {
    let mut context = TextContext::default();
    let style = Style {
        line_height: Some(20.0),
        ..Style::default()
    };
    let run = |text| Run::text(text, style.clone());
    let mut width = |text| {
        let layout = context.layout(&[run(text)], Paragraph::default(), UNBOUNDED);
        f64::from(layout.width())
    };
    let (one, two, wrapped) = (width("one "), width("one two"), width("one two "));

    // The second run continues on the second line.
    let runs = [run("one "), run("two three"), run(" four")];
    let bounds = at_most(wrapped as f32 + 2.0);
    let layout = context.layout(&runs, Paragraph::default(), bounds);
    let at = |x: f64, y: f64| layout.run_at(Point::new(x, y));
    assert_eq!(at(2.0, 10.0), Some(0));
    assert_eq!(at(one + 2.0, 10.0), Some(1));
    assert_eq!(at(2.0, 30.0), Some(1));
    // Not in the space after a line, or outside.
    assert_eq!(at(two + 2.0, 10.0), None);
    assert_eq!(at(-1.0, 10.0), None);
    assert_eq!(at(2.0, -1.0), None);
    assert_eq!(at(2.0, 100.0), None);

    let line = Rect::new(one, 0.0, two, 20.0);
    let area = layout.runs_area(&[1]).unwrap();
    assert_eq!((area.x0, area.y0, area.y1), (0.0, 0.0, 40.0));
    let first = layout.runs_area(&[0]).unwrap();
    assert!(
        (first.x1 - line.x0).abs() < 1.0 && first.y1 == line.y1,
        "{first:?}"
    );
    assert_eq!(layout.runs_area(&[0, 1]).unwrap(), area.union(first));
    assert_eq!(layout.runs_area(&[3]), None);

    // An ellipsis belongs to the text next to it, and the end to its own run.
    let head = context.layout(&runs, cut(1, Ellipsize::Head), at_most(two as f32));
    assert!(head.text().ends_with("four"), "{head:?}");
    let end = f64::from(head.width()) - 3.0;
    assert_eq!(head.run_at(Point::new(end, 10.0)), Some(2));
    // What was cut is nowhere.
    let short = context.layout(&runs, cut(1, Ellipsize::Tail), at_most(two as f32));
    assert_eq!(short.runs_area(&[2]), None);
    let tail = context.layout(&runs, cut(2, Ellipsize::Tail), at_most(two as f32 + 2.0));
    assert_eq!(tail.run_at(Point::new(2.0, 30.0)), Some(1));
}

#[test]
fn places_views_in_lines() {
    let mut context = TextContext::default();
    let view = || Run::view(Size::new(30.0, 40.0), Style::default());
    let one = context.layout(&[plain("one ")], Paragraph::default(), UNBOUNDED);
    let word = context.layout(&[plain("one two")], Paragraph::default(), UNBOUNDED);

    let runs = [plain("one "), view(), plain(" two")];
    let layout = context.layout(&runs, Paragraph::default(), UNBOUNDED);
    let [(1, frame)] = layout.views().collect::<Vec<_>>()[..] else {
        panic!("expected a view");
    };
    assert_eq!(frame.size(), Size::new(30.0, 40.0));
    assert!((frame.x0 - f64::from(one.width())).abs() < 6.0);
    // It makes the line taller, and is as low as the letters.
    assert!((layout.width() - word.width() - 30.0).abs() < 6.0);
    assert!(layout.height() > 40.0);
    let baseline = f64::from(drawn(&layout)[0].glyphs[0].y);
    assert!((frame.y1 - baseline).abs() < 0.01);
    // It isn't text.
    assert_eq!(layout.run_at(frame.center()), None);

    // It wraps like a word.
    let bounds = at_most(word.width());
    let layout = context.layout(&runs, Paragraph::default(), bounds);
    let (_, frame) = layout.views().next().unwrap();
    assert!(layout.line_count() > 1);
    assert!(f64::from(word.width()) >= frame.x1);
    let runs = [plain("one two"), view()];
    let layout = context.layout(&runs, Paragraph::default(), bounds);
    let (_, frame) = layout.views().next().unwrap();
    assert_eq!((layout.line_count(), frame.x0), (2, 0.0));
    assert!(frame.y0 >= f64::from(word.height()) - 1.0);
}

#[test]
fn cuts_views_with_their_text() {
    let mut context = TextContext::default();
    let view = || Run::view(Size::new(30.0, 10.0), Style::default());
    let runs = [view(), plain("one two three four "), view(), plain("\nend")];
    let mut shown = |ellipsize, width| {
        let layout = context.layout(&runs, cut(1, ellipsize), at_most(width));
        assert_eq!(layout.line_count(), 1);
        assert!(layout.width() <= width);
        layout.views().map(|(run, _)| run).collect::<Vec<_>>()
    };
    assert_eq!(shown(Ellipsize::Tail, 300.0), [0, 2]);
    assert_eq!(shown(Ellipsize::Tail, 90.0), [0]);
    assert_eq!(shown(Ellipsize::Tail, 20.0), []);
    assert_eq!(shown(Ellipsize::Head, 90.0), []);
}

#[test]
fn styles_the_line_around_views() {
    let mut context = TextContext::default();
    let style = Style {
        background: Some(Color::BLACK),
        decoration: Some(Decoration {
            underline: true,
            strikethrough: false,
            style: LineStyle::Solid,
            color: RED,
        }),
        ..Style::default()
    };
    let runs = [
        Run::text("one", style.clone()),
        Run::view(Size::new(30.0, 10.0), style.clone()),
        Run::text("two", style),
    ];
    let layout = context.layout(&runs, Paragraph::default(), UNBOUNDED);
    let (_, view) = layout.views().next().unwrap();
    let [(color, background), (_, before), (_, after)] = filled(&layout)[..] else {
        panic!("{:?}", filled(&layout));
    };
    assert_eq!(color, Color::BLACK);
    // The background is behind it too, but there's no line under it.
    assert!(background.x0 == 0.0 && background.x1 > view.x1);
    assert!(before.x1 <= view.x0 + 0.01 && after.x0 >= view.x1 - 0.01);
}

/// Which side of a wide layout each line is on.
fn sides(layout: &TextLayout) -> Vec<&'static str> {
    let lines = layout.lines();
    let side = |x0: f64, x1: f64| match (x0 < 1.0, x1 > f64::from(layout.width()) - 1.0) {
        (true, false) => "left",
        (false, true) => "right",
        _ => "neither",
    };
    lines
        .iter()
        .map(|line| side(line.frame.x0, line.frame.x1))
        .collect()
}

#[test]
fn breaks_words_longer_than_a_line() {
    let mut context = TextContext::default();
    let runs = [plain("a wwwwwwwwwwwwwwwwwwww b")];
    let layout = context.layout(&runs, Paragraph::default(), at_most(80.0));
    assert!(layout.line_count() > 3);
    for line in layout.lines() {
        assert!(line.frame.x1 <= 80.0, "{line:?}");
    }
}

#[test]
fn each_paragraph_has_a_direction() {
    let mut context = TextContext::default();
    let bounds = Bounds {
        min_width: 300.0,
        ..at_most(300.0)
    };
    let mut sides_of = |text, direction, alignment| {
        let paragraph = Paragraph {
            direction,
            ..aligned(alignment)
        };
        sides(&context.layout(&[plain(text)], paragraph, bounds))
    };
    let mixed = "one\nשלום\n12\nאחת one\none אחת";
    let (auto, start) = (BaseDirection::Auto, Alignment::Start);
    assert_eq!(
        sides_of(mixed, auto, start),
        ["left", "right", "left", "right", "left"]
    );
    assert_eq!(
        sides_of(mixed, auto, Alignment::End),
        ["right", "left", "right", "left", "right"]
    );
    assert_eq!(sides_of(mixed, auto, Alignment::Left), ["left"; 5]);
    assert_eq!(sides_of(mixed, BaseDirection::Rtl, start), ["right"; 5]);
    assert_eq!(sides_of(mixed, BaseDirection::Ltr, start), ["left"; 5]);
    // The direction of what's inside an isolate doesn't count.
    assert_eq!(
        sides_of("\u{2067}שלום\u{2069} one\nשלום", auto, start),
        ["left", "right"]
    );
}

#[test]
fn directions_dont_change_lines() {
    let mut context = TextContext::default();
    for text in [
        "one\n\nשלום\r\n\none two three four\n",
        "\n\nשלום\none\n\n",
        "שלום\r\none",
    ] {
        let mut layout = |direction| {
            let paragraph = Paragraph {
                direction,
                ..Paragraph::default()
            };
            context.layout(&[plain(text)], paragraph, at_most(60.0))
        };
        let (split, whole) = (layout(BaseDirection::Auto), layout(BaseDirection::Ltr));
        let lines = |layout: &TextLayout| -> Vec<_> {
            let lines = layout.lines().into_iter();
            lines.map(|line| line.text.to_owned()).collect()
        };
        assert_eq!(lines(&split), lines(&whole));
        assert_eq!(lines(&split).concat(), text);
        assert_eq!(split.height(), whole.height(), "{text:?}");
    }
}

#[test]
fn cuts_paragraphs_with_directions() {
    let mut context = TextContext::default();
    let runs = [plain("one two\nשלום לכולם שלום לכולם\nthree four five")];
    let mut lines = |max_lines, ellipsize| {
        let layout = context.layout(&runs, cut(max_lines, ellipsize), at_most(80.0));
        assert!(layout.width() <= 80.0);
        let lines = layout.lines().into_iter();
        lines.map(|line| line.text.to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(lines(1, Ellipsize::Tail), ["one two…"]);
    let two = lines(2, Ellipsize::Tail);
    assert_eq!(two[0], "one two\n");
    assert!(
        two[1].starts_with("שלום") && two[1].ends_with('…'),
        "{two:?}"
    );
    let head = lines(1, Ellipsize::Head);
    assert!(
        head[0].starts_with('…') && head[0].ends_with("five"),
        "{head:?}"
    );
    let middle = lines(1, Ellipsize::Middle);
    assert!(
        middle[0].starts_with("one") && middle[0].ends_with("five"),
        "{middle:?}"
    );
}

#[test]
fn describes_its_lines() {
    let mut context = TextContext::default();
    let large = Style {
        font_size: 28.0,
        ..Style::default()
    };
    let runs = [
        plain("one two "),
        Run::text("Three", large),
        plain("\n\nfour"),
    ];
    let layout = context.layout(&runs, Paragraph::default(), at_most(90.0));
    let lines = layout.lines();
    let texts: Vec<_> = lines.iter().map(|line| line.text).collect();
    assert_eq!(texts, ["one two ", "Three\n", "\n", "four"]);
    assert_eq!(lines[0].frame.origin(), Point::ZERO);
    assert!(lines[0].frame.width() > 0.0 && lines[2].frame.width() == 0.0);
    for pair in lines.windows(2) {
        assert!((pair[0].frame.y1 - pair[1].frame.y0).abs() < 0.01);
    }
    for (line, glyphs) in [(&lines[0], 0), (&lines[1], 1)] {
        assert!((line.ascender + line.descender - line.frame.height()).abs() < 0.01);
        assert!(line.ascender > line.cap_height && line.cap_height > line.x_height);
        let baseline = f64::from(drawn(&layout)[glyphs].glyphs[0].y);
        assert!((line.frame.y0 + line.ascender - baseline).abs() < 0.01);
    }
    assert!((lines[1].cap_height - lines[0].cap_height * 2.0).abs() < 0.01);
}

#[test]
fn aligns_vertically() {
    let mut context = TextContext::default();
    let runs = [
        plain("one\n"),
        Run::view(Size::new(10.0, 10.0), Style::default()),
    ];
    let mut layout = |vertical_alignment, min_height| {
        let paragraph = Paragraph {
            vertical_alignment,
            ..Paragraph::default()
        };
        let bounds = Bounds {
            min_height,
            ..UNBOUNDED
        };
        context.layout(&runs, paragraph, bounds)
    };
    let top = layout(VerticalAlignment::Top, 100.0);
    let free = f64::from(100.0 - top.height());
    for (alignment, moved) in [
        (VerticalAlignment::Center, free / 2.0),
        (VerticalAlignment::Bottom, free),
    ] {
        let layout_ = layout(alignment, 100.0);
        assert_eq!(layout_.height(), top.height());
        let y = |layout: &TextLayout| f64::from(drawn(layout)[0].glyphs[0].y);
        let shift = drawn(&layout_)[0].transform.translation().y + y(&layout_)
            - drawn(&top)[0].transform.translation().y
            - y(&top);
        assert!((shift - moved).abs() <= 0.5, "{shift} isn't {moved}");
        let view = |layout: &TextLayout| layout.views().next().unwrap().1.y0;
        assert!((view(&layout_) - view(&top) - moved).abs() < 0.01);
        assert_eq!(layout_.run_at(Point::new(5.0, moved + 5.0)), Some(0));
        // There's no room.
        assert_eq!(drawn(&layout(alignment, 5.0)), drawn(&top));
    }
}

#[test]
fn makes_letters_smaller_to_fit() {
    let mut context = TextContext::default();
    let small = Style {
        font_size: 10.0,
        ..Style::default()
    };
    let large = Style {
        font_size: 40.0,
        ..Style::default()
    };
    let runs = [Run::text("one two ", large), Run::text("three", small)];
    let mut fit = |max_lines, max_width, max_height, min_scale| {
        let paragraph = Paragraph {
            min_scale,
            ..cut(max_lines, Ellipsize::Tail)
        };
        let bounds = Bounds {
            max_height,
            ..at_most(max_width)
        };
        let layout = context.layout(&runs, paragraph, bounds);
        let sizes: Vec<_> = drawn(&layout).iter().map(|run| run.font_size).collect();
        (layout, sizes)
    };
    let infinite = f32::INFINITY;
    // It fits already.
    assert_eq!(fit(1, 400.0, infinite, 0.1).1, [40.0, 10.0]);

    let (layout, sizes) = fit(1, 100.0, infinite, 0.1);
    assert_eq!((layout.line_count(), layout.text()), (1, "one two three"));
    assert!((sizes[0] - sizes[1] * 4.0).abs() < 0.01);
    assert!(
        sizes[0] < 40.0 && layout.width() > 90.0,
        "{layout:?} {sizes:?}"
    );
    // The same again in the size it measured.
    let again = fit(1, layout.width(), layout.height(), 0.1);
    assert_eq!(drawn(&again.0), drawn(&layout));

    let (layout, sizes) = fit(0, 200.0, 30.0, 0.1);
    assert!(layout.height() <= 30.0 && sizes[0] > 15.0, "{sizes:?}");

    // They don't get smaller than this, and are cut then.
    let (layout, sizes) = fit(1, 60.0, infinite, 0.5);
    assert_eq!(sizes[0], 20.0);
    assert!(layout.text().ends_with('…'));
}

#[test]
fn line_breaks_can_be_strict() {
    let mut context = TextContext::default();
    // The small letter can't start a line when it's strict.
    let runs = [plain("ああぁああ")];
    let two = context
        .layout(&[plain("ああ")], Paragraph::default(), UNBOUNDED)
        .width();
    let mut first_line = |line_break| {
        let paragraph = Paragraph {
            line_break,
            ..Paragraph::default()
        };
        let layout = context.layout(&runs, paragraph, at_most(two));
        layout.lines()[0].text.to_owned()
    };
    assert_eq!(first_line(LineBreak::Strict), "あ");
    assert_eq!(first_line(LineBreak::Normal), "ああ");
    assert_eq!(first_line(LineBreak::Loose), "ああ");
}

#[test]
fn finds_app_fonts_by_family_and_by_file() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/window-tests");
    let path = folder.join("app/fonts/Cantarell-Bold.otf");
    let font = FontFile::load(&path).unwrap();
    let mut context = TextContext::new(&[font]);
    let mut is_bold = |font_family| {
        let style = Style {
            font_family: Some(font_family),
            ..Style::default()
        };
        let runs = [Run::text("one", style)];
        let layout = context.layout(&runs, Paragraph::default(), UNBOUNDED);
        let glyphs = drawn(&layout);
        glyphs[0].font_data.data.as_ref() == std::fs::read(&path).unwrap()
    };
    assert!(is_bold("Cantarell"));
    assert!(is_bold("Cantarell-Bold"));
    assert!(!is_bold("sans-serif"));

    let error = FontFile::load(&folder.join("Cargo.toml")).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidData);
}

/// The characters of each line, with a `|` where a word starts.
fn words(layout: &TextLayout) -> Vec<String> {
    let mut lines = vec![String::new(); layout.line_count()];
    let mut end = 0;
    for span in layout.spans() {
        assert_eq!(span.range.start, end);
        for character in &span.characters {
            if character.starts_word {
                lines[span.line].push('|');
            }
            let next = end + usize::from(character.length);
            lines[span.line].push_str(&layout.text()[end..next]);
            end = next;
        }
        assert_eq!(span.range.end, end);
        let width: f32 = span
            .characters
            .iter()
            .map(|character| character.width)
            .sum();
        assert!(
            (f64::from(width) - span.area.width()).abs() < 0.1,
            "{span:?}"
        );
    }
    assert_eq!(end, layout.text().len());
    lines
}

#[test]
fn finds_letters_words_and_lines() {
    let mut context = TextContext::default();
    let mut layout = |text, bounds| context.layout(&[plain(text)], Paragraph::default(), bounds);
    let wide = f64::from(layout("one two ", UNBOUNDED).width());
    let wrapped = layout("one two, three\n\nfour\n", at_most(wide as f32 + 8.0));
    let lines = ["|one |two|, ", "|three\n", "\n", "|four\n", ""];
    assert_eq!(words(&wrapped), lines);

    // Each is where it's drawn.
    let spans = wrapped.spans();
    let two = spans[0].characters[4];
    let point = Point::new(f64::from(two.position + 1.0), 5.0);
    assert!(spans[0].area.contains(point));
    assert_eq!(spans[1].area.y0, spans[0].area.y1);

    // What looks like a single character is one.
    let emoji = layout("a👨‍👩‍👧e\u{301}", UNBOUNDED);
    let lengths = emoji.spans().into_iter().flat_map(|span| span.characters);
    let lengths: Vec<_> = lengths.map(|character| character.length).collect();
    assert_eq!(lengths, [1, 18, 3]);

    // AccessKit can't have more than 255 in one.
    let long = "word ".repeat(100);
    let long = layout(&long, UNBOUNDED);
    assert_eq!(words(&long), ["|word ".repeat(100)]);
    let spans = long.spans();
    assert_eq!(spans.len(), 2);
    assert!((spans[0].area.x1 - spans[1].area.x0).abs() < 0.1);
    assert_eq!(spans[1].characters[0].position, 0.0);
    let accents = "\u{301}".repeat(200);
    words(&layout(&format!("e{accents}"), UNBOUNDED));
}

#[test]
fn finds_letters_that_go_the_other_way() {
    let mut context = TextContext::default();
    let mut layout = |text| context.layout(&[plain(text)], Paragraph::default(), UNBOUNDED);
    let mixed = layout("one שלום two");
    assert_eq!(words(&mixed), ["|one |שלום |two"]);
    let spans = mixed.spans();
    let hebrew = spans.iter().find(|span| span.is_rtl).unwrap();
    assert!(hebrew.area.x0 > spans[0].area.x0 && hebrew.area.x1 <= spans.last().unwrap().area.x1);

    // The line break between them belongs to the first.
    assert_eq!(words(&layout("one\nשלום")), ["|one\n", "|שלום"]);
}

#[test]
fn finds_letters_of_what_is_cut() {
    let mut context = TextContext::default();
    let text = [plain("one two three four")];
    let width = context.layout(&[plain("one two…")], Paragraph::default(), UNBOUNDED);
    let bounds = at_most(width.width() + 1.0);
    let tail = context.layout(&text, cut(1, Ellipsize::Tail), bounds);
    assert_eq!(words(&tail).concat().replace('|', ""), tail.text());
    let view = Run::view(Size::new(30.0, 40.0), Style::default());
    let around = context.layout(
        &[plain("one "), view, plain(" two")],
        Paragraph::default(),
        UNBOUNDED,
    );
    assert_eq!(words(&around).concat().replace('|', ""), "one \u{fffc} two");
    let last = around.spans().pop().unwrap();
    assert!(
        (last.area.x1 - f64::from(around.width())).abs() < 1.5,
        "{last:?}"
    );
    assert_eq!(
        context.layout(&[], Paragraph::default(), UNBOUNDED).spans(),
        []
    );
}
