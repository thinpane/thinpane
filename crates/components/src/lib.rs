//! Native components that apps have of their own.

mod context;
mod rendered;

use std::{
    any::Any,
    fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use anyrender::Scene;
use kurbo::Point;
use modules::Value;
use serde::de::DeserializeOwned;

// What they draw with has to be of the same version.
pub use anyrender;
pub use kurbo;
pub use modules::{Error, Module};
pub use peniko;

pub use context::{Context, Host, Image, ImageSource};
pub use rendered::{Rendered, set_rendered, with_rendered};

/// Lines of text, whose letters a component places itself.
pub mod text {
    pub use text::{Bar, Cluster, Line, Metrics, Picture, Style};
}

/// A component that JavaScript finds under a name, with
/// `codegenNativeComponent('Name')`:
///
/// ```
/// use components::{
///     Component, Context, View,
///     anyrender::{AntiAliasing, PaintScene, Scene},
///     kurbo::Affine,
///     peniko::{Color, Fill},
/// };
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Square {
///     color: u32,
/// }
///
/// impl View for Square {
///     fn draw(&self, context: &Context) -> Scene {
///         let [alpha, red, green, blue] = self.color.to_be_bytes();
///         let mut scene = Scene::new();
///         scene.fill(
///             Fill::NonZero,
///             Affine::IDENTITY,
///             Color::from_rgba8(red, green, blue, alpha),
///             None,
///             &context.size.to_rect(),
///             AntiAliasing::Enabled,
///         );
///         scene
///     }
/// }
///
/// fn square() -> Component {
///     Component::view("Square", |square: Square| square)
/// }
/// ```
///
/// Its properties can have any type that `serde` can deserialize. Those that JavaScript
/// leaves out, or sets to `null` or `undefined`, are missing. Colors are 0xAARRGGBB.
pub struct Component {
    name: &'static str,
    is_nested: bool,
    make: Box<Make>,
}

type Make = dyn Fn(Value) -> Result<Element, modules::ValueError> + Send + Sync;

impl Component {
    /// A view of its own, which has the styles of any other. It's made of its properties
    /// whenever they change, and not on the main thread.
    pub fn view<Properties: DeserializeOwned, Made: View>(
        name: &'static str,
        make: impl Fn(Properties) -> Made + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            is_nested: false,
            make: Box::new(move |properties| {
                let properties = Properties::deserialize(properties)?;
                Ok(Element::View(Arc::new(make(properties))))
            }),
        }
    }

    /// One that only means something to the [`View`] it's in. As far as layout knows, it
    /// covers all of that.
    pub fn nested<Properties: DeserializeOwned, Made: Any + Send + Sync>(
        name: &'static str,
        make: impl Fn(Properties) -> Made + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            is_nested: true,
            make: Box::new(move |properties| {
                let properties = Properties::deserialize(properties)?;
                Ok(Element::Nested(Arc::new(make(properties))))
            }),
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn is_nested(&self) -> bool {
        self.is_nested
    }

    /// One that shows nothing, for when it can't be made.
    pub fn nothing(&self) -> Element {
        if self.is_nested {
            Element::Nested(Arc::new(()))
        } else {
            Element::View(Arc::new(Nothing))
        }
    }

    /// Makes one with these properties, or says why it can't.
    pub fn make(&self, properties: Value) -> Result<Element, String> {
        let name = self.name;
        // Nothing of it is used after it panicked.
        match catch_unwind(AssertUnwindSafe(|| (self.make)(properties))) {
            Ok(Ok(element)) => Ok(element),
            Ok(Err(error)) => Err(format!("{name} can't use its properties: {error}")),
            Err(panic) => Err(format!(
                "{name} panicked: {}",
                modules::panic_message(&*panic)
            )),
        }
    }
}

/// What a component shows.
pub trait View: Any + Send + Sync {
    /// Draws it from (0, 0) to its size, in logical pixels. The rest is cut off. It's kept
    /// until its size, its properties or something in it changes.
    fn draw(&self, context: &Context) -> Scene;

    /// Finds the tag of what's at a point and nested in it, for the mouse and fingers. None if
    /// that's only the view itself.
    fn find(&self, _context: &Context, _point: Point) -> Option<i32> {
        None
    }
}

struct Nothing;

impl View for Nothing {
    fn draw(&self, _: &Context) -> Scene {
        Scene::new()
    }
}

/// What JavaScript put in a view, or in something else that's nested. Only app components
/// are here, and not React Native's.
pub struct Nested {
    /// JavaScript knows it by this too, with `findNodeHandle`.
    pub tag: i32,
    element: Element,
    pub nested: Vec<Self>,
}

impl Nested {
    pub fn new(tag: i32, element: Element, nested: Vec<Self>) -> Self {
        Self {
            tag,
            element,
            nested,
        }
    }

    /// What its component made, if that has this type.
    pub fn get<T: Any>(&self) -> Option<&T> {
        match &self.element {
            Element::View(view) => (&**view as &dyn Any).downcast_ref(),
            Element::Nested(nested) => nested.downcast_ref(),
        }
    }
}

/// What a component made.
#[derive(Clone)]
pub enum Element {
    View(Arc<dyn View>),
    Nested(Arc<dyn Any + Send + Sync>),
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::View(_) => "View",
            Self::Nested(_) => "Nested",
        })
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Named {
        name: String,
    }

    impl View for Named {
        fn draw(&self, _: &Context) -> Scene {
            Scene::new()
        }
    }

    fn named(name: Value) -> Value {
        Value::Object(vec![
            ("name".to_owned(), name),
            ("other".to_owned(), Value::Null),
        ])
    }

    #[test]
    fn makes_elements() {
        let name = || named(Value::Text("some".to_owned()));
        let view = Component::view("Outer", |named: Named| named);
        let nested = Component::nested("Inner", |Named { name }| name.len());
        assert!(!view.is_nested() && nested.is_nested());

        let view = Nested::new(2, view.make(name()).unwrap(), Vec::new());
        assert_eq!(view.get::<Named>().unwrap().name, "some");
        assert!(view.get::<usize>().is_none());
        let nested = Nested::new(4, nested.make(name()).unwrap(), Vec::new());
        assert_eq!(nested.get(), Some(&4_usize));
    }

    #[test]
    fn says_what_is_wrong() {
        let component = Component::nested("Inner", |Named { name }| assert!(name.is_empty()));
        let make = |name| component.make(named(name)).unwrap_err();
        assert_eq!(
            make(Value::Null),
            "Inner can't use its properties: it's null, not a string"
        );
        assert!(make(Value::Text("some".to_owned())).starts_with("Inner panicked: assertion"));
    }
}
