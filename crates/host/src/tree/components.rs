//! Views that components of the app draw. What's nested in one isn't in the tree with the
//! others, as only the component knows what to do with it.

use std::{any::Any, cell::RefCell, sync::Arc};

use anyrender::{PaintScene, Scene};
use components::{Element, Nested, View as Component};
use kurbo::{Affine, Size};
use peniko::Fill;

use super::ViewTree;

/// What makes a view one of these.
pub(super) struct Custom {
    component: Arc<dyn Component>,
    /// What's right inside of it, from back to front. Not all of it has to be known here.
    nested: Vec<i32>,
    /// What it's nested in, if it is.
    around: Option<i32>,
    /// What it draws, and for which size.
    drawn: RefCell<Option<(Size, Scene)>>,
}

/// One that's only something for the component around it.
pub(super) struct Part {
    element: Arc<dyn Any + Send + Sync>,
    nested: Vec<i32>,
    around: Option<i32>,
}

impl ViewTree {
    pub(super) fn set_element(&mut self, tag: i32, element: Element) {
        match element {
            Element::View(component) => {
                let view = self.view_mut(tag);
                if let Some(custom) = &mut view.custom {
                    custom.component = component;
                } else {
                    view.custom = Some(Box::new(Custom {
                        component,
                        nested: Vec::new(),
                        around: None,
                        drawn: RefCell::default(),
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
            Some(Nested::new(element, self.nested(*tag)))
        });
        nested.collect()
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
        let (_, content) = match &mut *drawn {
            Some(drawn) if drawn.0 == size => drawn,
            drawn => {
                let nested = self.nested(tag);
                drawn.insert((size, custom.component.draw(&nested, size)))
            }
        };
        if !content.commands.is_empty() {
            scene.push_clip_layer(Fill::NonZero, transform, &size.to_rect());
            content.replay(scene, transform);
            scene.pop_layer();
        }
    }
}
