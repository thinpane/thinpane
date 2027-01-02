//! The native components an app has of its own.

use std::collections::BTreeMap;

use cxx::UniquePtr;
use peniko::kurbo::Size;
use thinpane_native::{
    Component, Image, ImageSource, Nested, Redraw,
    internal::{Element, Host, Rendered},
};
use thinpane_text::{Glyphs, Line, Style};

use crate::{
    app_modules::to_values,
    ffi::{Elements, Token},
    text::TextContext,
};

/// By name.
pub struct AppComponents(BTreeMap<&'static str, Component>);

/// For C++.
pub struct ElementHandle {
    pub element: Element,
    problem: String,
}

impl ElementHandle {
    /// Why it shows nothing. Empty if it's fine.
    pub fn problem(&self) -> &str {
        &self.problem
    }
}

impl AppComponents {
    pub fn new(components: Vec<Component>) -> Self {
        let mut by_name = BTreeMap::new();
        for component in components {
            let name = component.name();
            let old = by_name.insert(name, component);
            assert!(old.is_none(), "there are two components called {name}");
        }
        Self(by_name)
    }

    pub fn has(&self, component: &str) -> bool {
        self.0.contains_key(component)
    }

    pub fn names(&self) -> Vec<String> {
        self.0.keys().map(|name| (*name).to_owned()).collect()
    }

    pub fn is_nested(&self, component: &str) -> bool {
        self.0[component].is_nested()
    }

    pub fn make(&self, component: &str, properties: Vec<Token>) -> Box<ElementHandle> {
        let mut values = to_values(properties);
        let properties = values.pop().expect("C++ sends an object");
        let component = &self.0[component];
        let (element, problem) = match component.make(properties) {
            Ok(element) => (element, String::new()),
            Err(problem) => (component.nothing(), problem),
        };
        Box::new(ElementHandle { element, problem })
    }
}

/// What JavaScript has rendered, which can be newer than what's shown.
pub struct RenderedElements {
    pub elements: UniquePtr<Elements>,
    pub text: TextContext,
}

impl Host for RenderedElements {
    fn line(&self, text: &str, style: &Style) -> Line {
        self.text.line(text, style)
    }

    fn glyphs(&self, text: &str, style: &Style) -> Vec<Glyphs> {
        self.text.glyphs(text, style)
    }

    fn redraw(&self) -> Redraw {
        Redraw::new(|| {})
    }

    fn image(&self, _: i32, _: &ImageSource, _: Size) -> Option<Image> {
        None
    }
}

impl Rendered for RenderedElements {
    fn find(&self, tag: i32) -> Option<(Nested, Size)> {
        let mut found = FoundView::default();
        self.elements.find(tag, &mut found);
        Some((found.view?, found.size))
    }
}

/// A view of a component, which C++ describes from the outside in.
#[derive(Default)]
pub struct FoundView {
    size: Size,
    /// Those that haven't ended, each in the one before it.
    open: Vec<Nested>,
    /// Once all of it is there.
    view: Option<Nested>,
}

impl FoundView {
    pub fn set_size(&mut self, width: f32, height: f32) {
        self.size = Size::new(width.into(), height.into());
    }

    /// What follows is nested in it until it ends.
    pub fn start(&mut self, tag: i32, element: &ElementHandle) {
        let nested = Nested::new(tag, element.element.clone(), Vec::new());
        self.open.push(nested);
    }

    pub fn end(&mut self) {
        let ended = self.open.pop().expect("only what started ends");
        match self.open.last_mut() {
            Some(around) => around.nested.push(ended),
            None => self.view = Some(ended),
        }
    }
}
