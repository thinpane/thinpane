//! Finds what elements refer to, and where they are.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    slice,
};

use thinpane_native::{
    Context, Nested,
    kurbo::{Affine, Point, Rect, Shape as _, Size, Vec2},
};

use crate::{
    Kind, Node, Svg,
    find::stroke,
    length::{Length, Reference},
    style::Style,
    text::PlacedTexts,
};

/// All that's in an `Svg`.
pub struct Document<'a> {
    pub context: &'a Context<'a>,
    /// By name. Only read when something is needed from it.
    named: OnceCell<HashMap<&'a str, &'a Nested>>,
    /// What's being followed.
    references: RefCell<Vec<&'a str>>,
    /// How many can still be followed. Small files can have more of them than anyone can
    /// wait for.
    left: Cell<u32>,
    /// That of what isn't in the place where it's shown.
    pub style: Style<'a>,
    /// Those in use at the moment.
    pub texts: RefCell<PlacedTexts>,
}

const MOST_REFERENCES: u32 = 100_000;

/// Where an element is.
#[derive(Clone, Copy)]
pub struct Place {
    /// From its own coordinates to those of what it's drawn in.
    pub transform: Affine,
    /// The size of the view box, which percentages are relative to.
    pub viewport: Size,
    /// All that can be seen of what it's drawn in.
    pub visible: Rect,
}

impl Place {
    pub fn resolve(&self, length: Length, reference: Reference) -> f64 {
        length.resolve(self.viewport, reference)
    }
}

/// What's inside of an element.
pub struct Contents<'a> {
    pub elements: &'a [Nested],
    pub place: Place,
    /// Where it's cut off, in the coordinates of the element.
    pub clip: Option<Rect>,
}

impl Contents<'_> {
    /// Whether that's so for a point in the coordinates of what the whole drawing is in, given
    /// the place of the element.
    pub fn cuts_off(&self, place: Place, point: Point) -> bool {
        self.clip
            .is_some_and(|clip| !clip.contains(place.transform.inverse() * point))
    }
}

/// As long as this exists, a reference can't lead to itself.
pub struct Following<'d, 'a>(&'d RefCell<Vec<&'a str>>);

impl Drop for Following<'_, '_> {
    fn drop(&mut self) {
        self.0.borrow_mut().pop();
    }
}

impl<'a> Document<'a> {
    pub fn new(context: &'a Context<'a>, style: Style<'a>) -> Self {
        Self {
            context,
            named: OnceCell::new(),
            references: RefCell::default(),
            left: Cell::new(MOST_REFERENCES),
            style,
            texts: RefCell::default(),
        }
    }

    /// The first element with a name. None if there isn't one, or if it's part of itself.
    pub fn follow(&self, name: &str) -> Option<(&'a Nested, Following<'_, 'a>)> {
        let named = self.named.get_or_init(|| {
            let mut named = HashMap::new();
            collect(self.context.nested, &mut named);
            named
        });
        let (&name, &element) = named.get_key_value(name)?;
        let mut references = self.references.borrow_mut();
        if references.contains(&name) || self.left.get() == 0 {
            return None;
        }
        self.left.update(|left| left - 1);
        references.push(name);
        drop(references);
        Some((element, Following(&self.references)))
    }

    /// The same for one of a kind.
    pub fn follow_node(&self, name: &str) -> Option<(&'a Node, &'a [Nested], Following<'_, 'a>)> {
        let (element, following) = self.follow(name)?;
        Some((element.get()?, &element.nested, following))
    }

    /// What's in an `Svg` that's in another.
    pub fn svg(svg: &'a Svg, nested: &'a [Nested], place: Place) -> Option<Contents<'a>> {
        let size = Size::new(
            place.resolve(svg.width(), Reference::Width),
            place.resolve(svg.height(), Reference::Height),
        );
        let (inside, viewport) = svg.view_box.place(size)?;
        Some(Contents {
            elements: nested,
            place: Place {
                transform: place.transform * inside,
                viewport,
                ..place
            },
            clip: Some(size.to_rect()),
        })
    }

    /// Calls a function with what's in an element, if it shows that.
    pub fn enter(
        &self,
        node: &'a Node,
        nested: &'a [Nested],
        place: Place,
        then: impl FnOnce(Contents<'a>),
    ) {
        match &node.kind {
            Kind::Group | Kind::Text(_) => then(Contents {
                elements: nested,
                place,
                clip: None,
            }),
            Kind::Use(used) => {
                let Some((element, _following)) =
                    used.href.as_ref().and_then(|name| self.follow(name))
                else {
                    return;
                };
                let origin = Vec2::new(
                    place.resolve(used.x, Reference::Width),
                    place.resolve(used.y, Reference::Height),
                );
                let place = Place {
                    transform: place.transform * Affine::translate(origin),
                    ..place
                };
                if let Some(Kind::Symbol(view_box)) = element.get::<Node>().map(|node| &node.kind) {
                    // `react-native-svg` sets those that aren't there to 0.
                    let length = |length: Length, reference| match place.resolve(length, reference)
                    {
                        0.0 => place.resolve(Length::FULL, reference),
                        length => length,
                    };
                    let size = Size::new(
                        length(used.width, Reference::Width),
                        length(used.height, Reference::Height),
                    );
                    let Some((inside, viewport)) = view_box.place(size) else {
                        return;
                    };
                    then(Contents {
                        elements: &element.nested,
                        place: Place {
                            transform: place.transform * inside,
                            viewport,
                            ..place
                        },
                        clip: Some(size.to_rect() + origin),
                    });
                } else {
                    then(Contents {
                        elements: slice::from_ref(element),
                        place,
                        clip: None,
                    });
                }
            }
            _ => {}
        }
    }

    /// The area of an element's shapes in its own coordinates, with their strokes or without.
    /// None if it has none. The style is the element's.
    pub fn bounds(
        &self,
        node: &'a Node,
        nested: &'a [Nested],
        place: Place,
        style: &Style<'a>,
        with_strokes: bool,
    ) -> Option<Rect> {
        let place = Place {
            transform: Affine::IDENTITY,
            ..place
        };
        self.bounds_in(node, nested, place, style, with_strokes)
    }

    fn bounds_in(
        &self,
        node: &'a Node,
        nested: &'a [Nested],
        place: Place,
        style: &Style<'a>,
        with_strokes: bool,
    ) -> Option<Rect> {
        match &node.kind {
            Kind::Shape(shape) => {
                let outline = shape.outline(place.viewport);
                if outline.is_empty() {
                    return None;
                }
                let bounds = (place.transform * &*outline).bounding_box();
                if !with_strokes || style.stroke().is_none() {
                    return Some(bounds);
                }
                let line = style.line(place.viewport);
                let stroke = if node.attributes.keeps_stroke_width {
                    stroke(&(place.transform * &*outline), &line)
                } else {
                    place.transform * stroke(&outline, &line)
                };
                // A line without a length has none, and nothing would be at (0, 0).
                return Some(if stroke.is_empty() {
                    bounds
                } else {
                    bounds.union(stroke.bounding_box())
                });
            }
            Kind::Image(image) => {
                return Some(place.transform.transform_rect_bbox(image.area(place)));
            }
            Kind::Text(_) => {
                if !style.is_in_text {
                    self.place_text(node, nested, place, style);
                }
                if let Some(text) = self.placed_text(node) {
                    let bounds = text.bounds()?;
                    return Some(place.transform.transform_rect_bbox(bounds));
                }
            }
            _ => {}
        }
        let style = style.for_contents(node);
        let mut bounds = None;
        self.enter(node, nested, place, |contents| {
            bounds = self.all_bounds(contents.elements, contents.place, &style, with_strokes);
        });
        bounds
    }

    fn all_bounds(
        &self,
        elements: &'a [Nested],
        place: Place,
        style: &Style<'a>,
        with_strokes: bool,
    ) -> Option<Rect> {
        elements
            .iter()
            .filter_map(|element| {
                if let Some(svg) = element.get::<Svg>() {
                    let contents = Self::svg(svg, &element.nested, place)?;
                    let style = svg.style(style);
                    return self.all_bounds(
                        contents.elements,
                        contents.place,
                        &style,
                        with_strokes,
                    );
                }
                let node = element.get::<Node>()?;
                if node.attributes.is_hidden {
                    return None;
                }
                let transform = place.transform * node.attributes.transform;
                let place = Place { transform, ..place };
                let style = style.inside(&node.attributes);
                self.bounds_in(node, &element.nested, place, &style, with_strokes)
            })
            .reduce(|all, bounds| all.union(bounds))
    }
}

fn collect<'a>(elements: &'a [Nested], named: &mut HashMap<&'a str, &'a Nested>) {
    for element in elements {
        let node = element.get::<Node>();
        if let Some(name) = node.and_then(|node| node.attributes.name.as_deref()) {
            named.entry(name).or_insert(element);
        }
        collect(&element.nested, named);
    }
}
