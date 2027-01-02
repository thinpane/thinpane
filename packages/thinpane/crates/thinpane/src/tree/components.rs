//! Views that components of the app draw. What's nested in one isn't in the tree with the
//! others, as only the component knows what to do with it.

use std::{
    any::Any,
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyrender::{PaintScene, Scene};
use kurbo::{Affine, Point, Size};
use peniko::Fill;
use thinpane_native::{
    Context, ImageSource, Input, Nested, Redraw, View as Component,
    internal::{Element, Host},
};
use thinpane_runtime::{Frame, HttpHeader, Image, ResizeMode, TextContext};
use thinpane_text::{Glyphs, Line, Style};

use super::ViewTree;
use crate::{
    image::{ImageEvent, ImageView},
    image_loader::ImageLoader,
};

/// What makes a view one of these.
pub(super) struct Custom {
    pub(super) component: Arc<dyn Component>,
    /// What's right inside of it, from back to front. Not all of it has to be known here.
    nested: Vec<i32>,
    /// What it's nested in, if it is.
    around: Option<i32>,
    text: TextContext,
    /// What it draws, and for which size and scale.
    drawn: RefCell<Option<((Size, f64), Scene)>>,
    /// Whether it wants to be drawn again. It can only ask for that once until it is.
    is_outdated: Arc<AtomicBool>,
    redraw: Redraw,
    /// Those it used when it was drawn last.
    images: RefCell<Vec<PartImage>>,
}

/// The image of something in a component's view.
struct PartImage {
    tag: i32,
    /// The largest it's shown, in logical pixels. Nothing for its own size.
    size: Size,
    /// Whether it's still used.
    is_used: bool,
    view: ImageView,
}

/// What a component can use.
struct Tools<'a> {
    text: &'a TextContext,
    redraw: &'a Redraw,
    /// Only while drawing.
    images: Option<&'a RefCell<Vec<PartImage>>>,
}

impl Host for Tools<'_> {
    fn line(&self, text: &str, style: &Style) -> Line {
        self.text.line(text, style)
    }

    fn glyphs(&self, text: &str, style: &Style) -> Vec<Glyphs> {
        self.text.glyphs(text, style)
    }

    fn redraw(&self) -> Redraw {
        self.redraw.clone()
    }

    fn image(&self, tag: i32, source: &ImageSource, size: Size) -> Option<thinpane_native::Image> {
        let mut images = self.images?.borrow_mut();
        let index = images.iter().position(|image| image.tag == tag);
        let index = index.unwrap_or_else(|| {
            images.push(PartImage {
                tag,
                size,
                is_used: false,
                view: ImageView::default(),
            });
            images.len() - 1
        });
        let image = &mut images[index];
        // It can be in several places, some of which need more of its pixels.
        let is_whole = size.is_zero_area() || (image.is_used && image.size.is_zero_area());
        image.size = match (is_whole, image.is_used) {
            (true, _) => Size::ZERO,
            (false, true) => image.size.max(size),
            (false, false) => size,
        };
        image.is_used = true;
        image.view.set(to_image(source, image.size));
        let picture = image.view.picture()?;
        Some(thinpane_native::Image {
            size: Size::new(picture.size.0.into(), picture.size.1.into()),
            pixels: picture.pixels.clone(),
        })
    }
}

fn to_image(source: &ImageSource, size: Size) -> Image {
    let headers = source.headers.iter().map(|(name, value)| HttpHeader {
        name: name.clone(),
        value: value.clone(),
    });
    Image {
        source: thinpane_runtime::ImageSource {
            uri: source.uri.clone(),
            headers: headers.collect(),
            ..thinpane_runtime::ImageSource::default()
        },
        scale: 1.0,
        resize_mode: if size.is_zero_area() {
            ResizeMode::None
        } else {
            ResizeMode::Cover
        },
        area: Frame {
            x: 0.0,
            y: 0.0,
            width: size.width as f32,
            height: size.height as f32,
        },
        blur: 0.0,
        is_tinted: false,
        tint: 0,
        default_source: thinpane_runtime::ImageSource::default(),
        default_scale: 1.0,
    }
}

impl Custom {
    /// Returns whether that's done, and whether there's something else to draw now. The events
    /// come with the tags of what the images are in.
    pub(super) fn load_images(
        &mut self,
        loader: &mut ImageLoader,
        scale: f64,
        events: &mut Vec<(i32, ImageEvent)>,
    ) -> (bool, bool) {
        let (mut is_done, mut is_changed) = (true, false);
        for PartImage { tag, view, .. } in self.images.get_mut() {
            let shown = |view: &ImageView| view.picture().map(|picture| picture.pixels.data.id());
            let before = shown(view);
            is_done &= view.load(loader, scale, |event| events.push((*tag, event)));
            is_changed |= shown(view) != before;
        }
        (is_done, is_changed)
    }
}

/// One that's only something for the component around it.
pub(super) struct Part {
    element: Arc<dyn Any + Send + Sync>,
    nested: Vec<i32>,
    around: Option<i32>,
}

impl ViewTree {
    pub(super) fn set_element(&mut self, tag: i32, element: Element, text: TextContext) {
        match element {
            Element::View(component) => {
                let is_focused = self.is_active && self.focused() == Some(tag);
                if let Some(input) = component.input().filter(|_| is_focused) {
                    input.set_focused(true);
                }
                let request = Arc::clone(&self.frame_request);
                let view = self.view_mut(tag);
                if let Some(custom) = &mut view.custom {
                    custom.component = component;
                } else {
                    let is_outdated = Arc::new(AtomicBool::new(false));
                    let redraw = Redraw::new({
                        let is_outdated = Arc::clone(&is_outdated);
                        move || {
                            if !is_outdated.swap(true, Ordering::AcqRel) {
                                request();
                            }
                        }
                    });
                    view.custom = Some(Box::new(Custom {
                        component,
                        nested: Vec::new(),
                        around: None,
                        text,
                        drawn: RefCell::default(),
                        is_outdated,
                        redraw,
                        images: RefCell::default(),
                    }));
                }
            }
            Element::Nested(element) => {
                if let Some(part) = self.parts.get_mut(&tag) {
                    part.element = element;
                } else {
                    // It was only created so far.
                    self.views.remove(&tag);
                    self.parts.insert(
                        tag,
                        Part {
                            element,
                            nested: Vec::new(),
                            around: None,
                        },
                    );
                }
            }
        }
        self.forget_drawing(tag);
    }

    /// What's nested in a component's view, or in what's in one. None for others.
    pub(super) fn nested_mut(&mut self, tag: i32) -> Option<&mut Vec<i32>> {
        if let Some(part) = self.parts.get_mut(&tag) {
            return Some(&mut part.nested);
        }
        let custom = self.views.get_mut(&tag)?.custom.as_mut()?;
        Some(&mut custom.nested)
    }

    /// Has to be called when something is nested in something else, or taken out of it.
    pub(super) fn set_around(&mut self, tag: i32, around: Option<i32>) {
        if let Some(part) = self.parts.get_mut(&tag) {
            part.around = around;
        } else if let Some(custom) = self
            .views
            .get_mut(&tag)
            .and_then(|view| view.custom.as_mut())
        {
            custom.around = around;
        }
    }

    /// Has to be called when a component's view, or something in one, changes.
    pub(super) fn forget_drawing(&mut self, tag: i32) {
        let mut next = Some(tag);
        while let Some(tag) = next {
            next = if let Some(part) = self.parts.get(&tag) {
                part.around
            } else {
                let view = self.views.get_mut(&tag);
                view.and_then(|view| view.custom.as_mut())
                    .and_then(|custom| {
                        *custom.drawn.get_mut() = None;
                        custom.around
                    })
            };
        }
    }

    /// The tags of what's right inside of a component's view, or of what's in one.
    fn nested_in(&self, tag: i32) -> &[i32] {
        if let Some(part) = self.parts.get(&tag) {
            return &part.nested;
        }
        let custom = self.views.get(&tag).and_then(|view| view.custom.as_ref());
        custom.map_or(&[], |custom| &custom.nested)
    }

    /// All that's inside of one, which isn't in the tree with the others.
    pub(super) fn all_nested(&self, tag: i32) -> Vec<i32> {
        let mut nested = self.nested_in(tag).to_owned();
        let mut next = 0;
        while let Some(tag) = nested.get(next) {
            nested.extend(self.nested_in(*tag));
            next += 1;
        }
        nested
    }

    /// The same, for the component.
    fn nested(&self, tag: i32) -> Vec<Nested> {
        let nested = self.nested_in(tag).iter().filter_map(|tag| {
            let element = if let Some(part) = self.parts.get(tag) {
                Element::Nested(Arc::clone(&part.element))
            } else {
                let custom = self.views.get(tag)?.custom.as_ref()?;
                Element::View(Arc::clone(&custom.component))
            };
            Some(Nested::new(*tag, element, self.nested(*tag)))
        });
        nested.collect()
    }

    /// The tag of what's at a point in a component's view, in its coordinates.
    pub(super) fn find_part(&self, tag: i32, point: Point) -> Option<i32> {
        let (view, data) = self.mounted(tag);
        let custom = view
            .custom
            .as_ref()
            .filter(|custom| !custom.nested.is_empty())?;
        let nested = self.nested(tag);
        let tools = Tools {
            text: &custom.text,
            redraw: &custom.redraw,
            images: None,
        };
        let context = Context::new(super::size(data), self.scale, &nested, &tools);
        custom.component.find(&context, point)
    }

    pub(super) fn draw_custom(
        &self,
        tag: i32,
        custom: &Custom,
        scene: &mut impl PaintScene,
        size: Size,
        transform: Affine,
    ) {
        let mut drawn = custom.drawn.borrow_mut();
        // What changes while it's drawn is for the next time.
        let is_outdated = custom.is_outdated.swap(false, Ordering::AcqRel);
        let place = (size, self.scale);
        let (_, content) = match &mut *drawn {
            Some(drawn) if drawn.0 == place && !is_outdated => drawn,
            drawn => {
                let nested = self.nested(tag);
                let tools = Tools {
                    text: &custom.text,
                    redraw: &custom.redraw,
                    images: Some(&custom.images),
                };
                for image in &mut *custom.images.borrow_mut() {
                    image.is_used = false;
                }
                let mut context = Context::new(size, self.scale, &nested, &tools);
                let cursor = custom.component.input().and_then(Input::cursor);
                context.shows_cursor =
                    self.shows_cursor || !cursor.is_some_and(|cursor| cursor.blinks);
                let content = custom.component.draw(&context);
                let mut images = custom.images.borrow_mut();
                images.retain(|image| image.is_used);
                if !images.is_empty() {
                    self.wanting.borrow_mut().insert(tag);
                }
                drawn.insert((place, content))
            }
        };
        for image in &*custom.images.borrow() {
            image.view.see(&self.frames);
        }
        if !content.commands.is_empty() {
            scene.push_clip_layer(Fill::NonZero, transform, &size.to_rect());
            content.replay(scene, transform);
            scene.pop_layer();
        }
    }
}
