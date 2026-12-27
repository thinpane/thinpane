//! The native components an app has of its own.

use std::collections::BTreeMap;

use components::{Component, Element};

use crate::{app_modules::to_values, ffi::Token};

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
