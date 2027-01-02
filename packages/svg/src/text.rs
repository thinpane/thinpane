//! Places the letters of texts.

use std::{
    collections::HashMap,
    iter,
    rc::Rc,
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Deserializer};
use thinpane_native::{
    Nested,
    kurbo::{Affine, BezPath, Point, Rect, Shape as _, Vec2},
    text::{Bar, Line, Picture},
};

use crate::{
    Kind, Node,
    document::{Document, Place},
    font::{Anchor, Font},
    length::{Length, Reference},
    style::Style,
};

/// A text, or a part of one. Only those that have nothing in them have letters.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Text {
    content: Option<String>,
    /// For each of its characters in turn.
    x: Vec<Length>,
    y: Vec<Length>,
    dx: Vec<Length>,
    dy: Vec<Length>,
    /// In degrees. The last one is for all that follow.
    rotate: Vec<Length>,
    #[serde(deserialize_with = "read_shift")]
    baseline_shift: Option<Shift>,
    alignment_baseline: Option<String>,
    /// Both of these.
    #[serde(deserialize_with = "read_vertical_align")]
    vertical_align: VerticalAlign,
    #[serde(skip)]
    line: Mutex<Option<ShapedLine>>,
}

/// Kept as finding it takes the longest, and it seldom changes.
struct ShapedLine {
    text: String,
    /// All that it depends on.
    style: String,
    line: Arc<Line>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shift {
    Sub,
    Super,
    /// Upwards.
    By(Length),
}

fn to_shift(text: &str) -> Option<Shift> {
    match text {
        "sub" => Some(Shift::Sub),
        "super" => Some(Shift::Super),
        "baseline" => Some(Shift::By(Length::Absolute(0.0))),
        _ => Length::parse(text).map(Shift::By),
    }
}

/// A length that's a number is one, and otherwise it's a text.
#[derive(Deserialize)]
#[serde(untagged)]
enum NumberOrText {
    Number(f64),
    Text(String),
}

fn read_shift<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Shift>, D::Error> {
    Ok(match NumberOrText::deserialize(deserializer)? {
        NumberOrText::Number(length) => Some(Shift::By(Length::Absolute(length))),
        NumberOrText::Text(text) => to_shift(&text),
    })
}

#[derive(Default)]
struct VerticalAlign {
    alignment: Option<String>,
    shift: Option<Shift>,
}

fn read_vertical_align<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<VerticalAlign, D::Error> {
    Ok(match NumberOrText::deserialize(deserializer)? {
        NumberOrText::Number(length) => VerticalAlign {
            alignment: None,
            shift: Some(Shift::By(Length::Absolute(length))),
        },
        NumberOrText::Text(text) => {
            let words = || text.split_whitespace();
            VerticalAlign {
                shift: words().find_map(to_shift),
                alignment: words()
                    .find(|word| to_shift(word).is_none())
                    .map(str::to_owned),
            }
        }
    })
}

impl Text {
    /// How far the letters are moved up, to have another line of the font where they're
    /// placed. None if it doesn't say.
    fn alignment(&self, line: &Line) -> Option<f64> {
        let own = self.alignment_baseline.as_ref();
        let name = own.or(self.vertical_align.alignment.as_ref())?;
        let metrics = &line.metrics;
        Some(match name.as_str() {
            "text-bottom" | "after-edge" | "text-after-edge" | "ideographic" | "bottom" => {
                metrics.descender
            }
            "middle" => -metrics.x_height / 2.0,
            "central" | "center" => (metrics.descender - metrics.ascender) / 2.0,
            "mathematical" => -metrics.ascender * 0.5,
            "hanging" => -metrics.ascender * 0.8,
            "text-top" | "before-edge" | "text-before-edge" | "top" => -metrics.ascender,
            _ => 0.0,
        })
    }

    fn shift(&self, font_size: f64) -> Option<f64> {
        let shift = self.baseline_shift.or(self.vertical_align.shift)?;
        Some(match shift {
            Shift::Sub => -font_size / 5.0,
            Shift::Super => font_size / 3.0,
            Shift::By(length) => length.of_font(font_size),
        })
    }

    fn line(&self, document: &Document, text: String, font: &Font) -> Arc<Line> {
        let mut features = String::new();
        let style = font.style(&mut features);
        let key = format!("{style:?}");
        let mut line = self.line.lock().unwrap();
        if let Some(shaped) = &*line
            && shaped.text == text
            && shaped.style == key
        {
            return Arc::clone(&shaped.line);
        }
        let shaped = Arc::new(document.context.line(&text, &style));
        *line = Some(ShapedLine {
            text,
            style: key,
            line: Arc::clone(&shaped),
        });
        shaped
    }
}

/// Letters where they are, in the coordinates of the text.
#[derive(Default)]
pub struct PlacedText {
    pub outline: BezPath,
    /// The lines under, over and through them.
    pub bars: BezPath,
    /// Emoji and others that have no outline.
    pub pictures: Vec<(Affine, Picture)>,
    /// The space that each letter takes.
    cells: Vec<(Affine, Rect)>,
}

impl PlacedText {
    pub fn bounds(&self) -> Option<Rect> {
        let cells = self.cells.iter();
        cells
            .map(|(place, cell)| place.transform_rect_bbox(*cell))
            .reduce(|all, cell| all.union(cell))
    }

    /// Between its letters counts too, as they're hard to hit.
    pub fn contains(&self, point: Point) -> bool {
        self.cells
            .iter()
            .any(|(place, cell)| cell.contains(place.inverse() * point))
    }
}

/// Those of a drawing, by their node.
pub type PlacedTexts = HashMap<*const Node, Rc<PlacedText>>;

/// A text, or a part of one, with letters somewhere in it.
struct Part<'a> {
    text: &'a Text,
    font_size: f64,
    around: Option<usize>,
    /// Of all the letters, those that it starts with.
    first: usize,
}

/// One that has letters itself.
struct Letters<'a> {
    node: &'a Node,
    /// The part that it is.
    part: usize,
    font: Font<'a>,
    text: String,
    /// How many characters there are before them.
    start: usize,
}

/// Letters that belong together.
struct PlacedCluster {
    origin: Point,
    /// In radians.
    angle: f64,
    advance: f64,
}

impl<'a> Document<'a> {
    /// Finds the place of everything in a text, for `placed_text`. Has to be called before
    /// what's in it is used. The style is the text's own.
    pub fn place_text(
        &self,
        node: &'a Node,
        nested: &'a [Nested],
        place: Place,
        style: &Style<'a>,
    ) {
        let (mut parts, mut letters) = (Vec::new(), Vec::new());
        collect(node, nested, style, None, &mut parts, &mut letters);
        clean_spaces(&mut letters);

        let lines: Vec<_> = letters
            .iter()
            .map(|letters| {
                let text = parts[letters.part].text;
                text.line(self, letters.text.clone(), &letters.font)
            })
            .collect();
        let mut pen = Pen::new(place);
        for (index, line) in lines.iter().enumerate() {
            pen.add(index, line, &letters, &parts);
        }
        pen.finish_chunk();

        let mut clusters = pen.clusters.into_iter();
        let mut texts = self.texts.borrow_mut();
        for (letters, line) in letters.iter().zip(&lines) {
            let clusters = clusters.by_ref().take(line.clusters.len()).collect();
            let placed = PlacedText::new(line, clusters, &letters.font);
            texts.insert(letters.node, Rc::new(placed));
        }
    }

    /// None if it has no letters itself.
    pub fn placed_text(&self, node: &Node) -> Option<Rc<PlacedText>> {
        self.texts.borrow().get(&std::ptr::from_ref(node)).cloned()
    }
}

fn collect<'a>(
    node: &'a Node,
    nested: &'a [Nested],
    style: &Style<'a>,
    around: Option<usize>,
    parts: &mut Vec<Part<'a>>,
    letters: &mut Vec<Letters<'a>>,
) {
    let Kind::Text(text) = &node.kind else {
        return;
    };
    let index = parts.len();
    parts.push(Part {
        text,
        font_size: style.font.size,
        around,
        first: letters.len(),
    });
    if let Some(content) = &text.content {
        letters.push(Letters {
            node,
            part: index,
            font: style.font.clone(),
            text: content.clone(),
            start: 0,
        });
        return;
    }
    for element in nested {
        if let Some(node) = element.get::<Node>()
            && !node.attributes.is_hidden
        {
            let style = style.inside(&node.attributes);
            collect(node, &element.nested, &style, Some(index), parts, letters);
        }
    }
}

/// Only one is left of those that follow each other, and none at the start and the end.
fn clean_spaces(letters: &mut [Letters]) {
    let mut follows_space = true;
    let mut characters = 0;
    for Letters { text, start, .. } in &mut *letters {
        *text = text
            .chars()
            .filter_map(|character| {
                let is_space = matches!(character, ' ' | '\t' | '\n' | '\r');
                let is_left_out = is_space && follows_space;
                follows_space = is_space;
                (!is_left_out).then_some(if is_space { ' ' } else { character })
            })
            .collect();
        *start = characters;
        characters += text.chars().count();
    }
    let last = letters.iter_mut().rfind(|letters| !letters.text.is_empty());
    if let Some(Letters { text, .. }) = last
        && text.ends_with(' ')
    {
        text.pop();
    }
}

fn is_space(text: &str) -> bool {
    text.starts_with([' ', '\u{a0}'])
}

/// Places letters one after the other.
struct Pen {
    place: Place,
    position: Point,
    clusters: Vec<PlacedCluster>,
    chunk: Chunk,
}

/// Letters that are placed as one, which start where one has a position of its own.
struct Chunk {
    first: usize,
    x: f64,
    anchor: Anchor,
}

impl Pen {
    fn new(place: Place) -> Self {
        Self {
            place,
            position: Point::ORIGIN,
            clusters: Vec::new(),
            chunk: Chunk {
                first: 0,
                x: 0.0,
                anchor: Anchor::Start,
            },
        }
    }

    fn add(&mut self, index: usize, line: &Line, all: &[Letters], parts: &[Part]) {
        let letters = &all[index];
        let font = &letters.font;
        // What the innermost part that has it says.
        let around = |read: &dyn Fn(&Part) -> Option<f64>| {
            let own = Some(&parts[letters.part]);
            iter::successors(own, |part| part.around.map(|around| &parts[around])).find_map(read)
        };
        let up = around(&|part| part.text.alignment(line)).unwrap_or(0.0)
            + around(&|part| part.text.shift(part.font_size)).unwrap_or(0.0);
        let mut next = letters.start;
        for cluster in &line.clusters {
            let text = &letters.text[cluster.range.clone()];
            // As they're drawn, so text from right to left starts where it's placed too.
            let index = next;
            next += text.chars().count();
            let place = self.place;
            // For this character.
            let find = |list: fn(&Text) -> &[Length], reference| {
                around(&|part| {
                    let length = list(part.text).get(index - all[part.first].start)?;
                    Some(place.resolve(length.with_font(part.font_size), reference))
                })
            };
            let x = find(|text| &text.x, Reference::Width);
            let y = find(|text| &text.y, Reference::Height);
            if x.is_some() || y.is_some() || index == 0 {
                self.finish_chunk();
                self.position =
                    Point::new(x.unwrap_or(self.position.x), y.unwrap_or(self.position.y));
                self.chunk = Chunk {
                    first: self.clusters.len(),
                    x: self.position.x,
                    anchor: font.anchor,
                };
            }
            self.position += Vec2::new(
                find(|text| &text.dx, Reference::Width).unwrap_or(0.0),
                find(|text| &text.dy, Reference::Height).unwrap_or(0.0),
            );
            let angle = around(&|part| {
                let angles = &part.text.rotate;
                let angle = angles
                    .get(index - all[part.first].start)
                    .or(angles.last())?;
                Some(angle.of_font(0.0).to_radians())
            });
            self.clusters.push(PlacedCluster {
                origin: self.position - Vec2::new(0.0, up),
                angle: angle.unwrap_or(0.0),
                advance: cluster.advance,
            });
            self.position.x += cluster.advance + font.spacing(is_space(text));
        }
    }

    /// Moves the letters since the last one, so that the right part is where they're placed.
    fn finish_chunk(&mut self) {
        let length = self.position.x - self.chunk.x;
        let offset = match self.chunk.anchor {
            Anchor::Start => return,
            Anchor::Middle => length / 2.0,
            Anchor::End => length,
        };
        for cluster in &mut self.clusters[self.chunk.first..] {
            cluster.origin.x -= offset;
        }
        self.position.x -= offset;
    }
}

impl PlacedText {
    fn new(line: &Line, clusters: Vec<PlacedCluster>, font: &Font) -> Self {
        let mut text = Self::default();
        let metrics = &line.metrics;
        for (placed, cluster) in clusters.iter().zip(&line.clusters) {
            let place = Affine::translate(placed.origin.to_vec2()) * Affine::rotate(placed.angle);
            text.outline.extend(place * &cluster.outline);
            if let Some(picture) = &cluster.picture {
                text.pictures.push((place, picture.clone()));
            }
            let cell = Rect::new(0.0, -metrics.ascender, cluster.advance, metrics.descender);
            text.cells.push((place, cell));
        }
        let decoration = font.decoration;
        let over = Bar {
            top: metrics.ascender,
            thickness: metrics.underline.thickness,
        };
        for bar in [
            decoration.is_under.then_some(metrics.underline),
            decoration.is_over.then_some(over),
            decoration.is_through.then_some(metrics.strikethrough),
        ]
        .into_iter()
        .flatten()
        {
            text.add_bar(bar, &clusters);
        }
        text
    }

    fn add_bar(&mut self, bar: Bar, clusters: &[PlacedCluster]) {
        // In one piece as long as it's straight, so that there's nothing to see in between.
        let is_straight = |a: &PlacedCluster, b: &PlacedCluster| {
            a.angle == 0.0 && b.angle == 0.0 && a.origin.y == b.origin.y && a.origin.x <= b.origin.x
        };
        for clusters in clusters.chunk_by(is_straight) {
            let (first, last) = (&clusters[0], &clusters[clusters.len() - 1]);
            let end = last.origin.x - first.origin.x + last.advance;
            let place = Affine::translate(first.origin.to_vec2()) * Affine::rotate(first.angle);
            let area = Rect::new(0.0, -bar.top, end, bar.thickness - bar.top);
            self.bars.extend(place * area.to_path(0.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use thinpane_native::{
        Context, Image, ImageSource, Redraw,
        internal::{Element, Host},
        kurbo::Size,
        text,
    };

    use super::*;
    use crate::attributes::Attributes;

    /// All letters are half as wide as they're high.
    struct Letters;

    impl Host for Letters {
        fn line(&self, text: &str, style: &text::Style) -> Line {
            let size = f64::from(style.font_size);
            let clusters = text.char_indices().map(|(start, letter)| text::Cluster {
                range: start..start + letter.len_utf8(),
                advance: size / 2.0,
                outline: Rect::new(0.0, -size, size / 2.0, 0.0).to_path(0.1),
                picture: None,
            });
            let mut clusters: Vec<_> = clusters.collect();
            if text.starts_with('א') {
                clusters.reverse();
            }
            Line {
                clusters,
                metrics: text::Metrics {
                    ascender: size,
                    ..text::Metrics::default()
                },
            }
        }

        fn glyphs(&self, _: &str, _: &text::Style) -> Vec<text::Glyphs> {
            Vec::new()
        }

        fn redraw(&self) -> Redraw {
            Redraw::new(|| {})
        }

        fn image(&self, _: i32, _: &ImageSource, _: Size) -> Option<Image> {
            None
        }
    }

    /// Where each letter starts.
    fn places(text: Text, parts: Vec<Text>) -> Vec<(f64, f64)> {
        let node = |text| Node {
            attributes: Attributes::default(),
            kind: Kind::Text(text),
        };
        let part = |text| {
            let element = Element::Nested(Arc::new(node(text)));
            Nested::new(0, element, Vec::new())
        };
        let nested: Vec<_> = parts.into_iter().map(part).collect();
        let text = node(text);
        let size = Size::new(200.0, 100.0);
        let context = Context::new(size, 1.0, &[], &Letters);
        let document = Document::new(&context, Style::default());
        let place = Place {
            transform: Affine::IDENTITY,
            viewport: size,
            visible: size.to_rect(),
        };
        document.place_text(&text, &nested, place, &document.style);
        let mut places = Vec::new();
        for element in &nested {
            let placed = document.placed_text(element.get().unwrap()).unwrap();
            places.extend(placed.cells.iter().map(|(place, _)| {
                let origin = place.translation();
                (origin.x, origin.y)
            }));
        }
        places
    }

    fn part(content: &str) -> Text {
        Text {
            content: Some(content.to_owned()),
            ..Text::default()
        }
    }

    fn lengths(lengths: &[f64]) -> Vec<Length> {
        lengths.iter().copied().map(Length::Absolute).collect()
    }

    #[test]
    fn follows_positions() {
        let text = Text {
            x: lengths(&[10.0, 50.0]),
            dy: vec![Length::Em(0.5)],
            ..Text::default()
        };
        let second = Text {
            y: lengths(&[90.0]),
            ..part("cd")
        };
        assert_eq!(
            places(text, vec![part("abb"), second]),
            [
                (10.0, 6.0),
                (50.0, 6.0),
                (56.0, 6.0),
                (62.0, 90.0),
                (68.0, 90.0)
            ]
        );
    }

    #[test]
    fn places_right_to_left() {
        let text = Text {
            x: lengths(&[10.0]),
            ..Text::default()
        };
        let places = places(text, vec![part("אב"), part("c")]);
        assert_eq!(places, [(10.0, 0.0), (16.0, 0.0), (22.0, 0.0)]);
    }

    #[test]
    fn leaves_out_spaces() {
        let text = vec![part("\n  a "), part(" \n b "), part(" ")];
        let places = places(Text::default(), text);
        assert_eq!(places, [(0.0, 0.0), (6.0, 0.0), (12.0, 0.0)]);
    }
}
