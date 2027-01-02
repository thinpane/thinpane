//! Lets functions of modules use what JavaScript has rendered.

use std::{cell::RefCell, rc::Rc};

use kurbo::Size;

use crate::{Context, Nested, context::Host};

/// The components that JavaScript has rendered, even if they weren't drawn yet.
pub trait Rendered: Host {
    /// The view of a component that has this tag, or that has it nested in it, with its size.
    /// None if there isn't one.
    fn find(&self, tag: i32) -> Option<(Nested, Size)>;
}

thread_local! {
    static RENDERED: RefCell<Option<Rc<dyn Rendered>>> = const { RefCell::new(None) };
}

/// Has to be called on JavaScript's thread.
pub fn set_rendered(rendered: Rc<dyn Rendered>) {
    RENDERED.set(Some(rendered));
}

/// Calls a function with the view of a component that has this tag, or that has it nested in
/// it, as JavaScript last rendered it. That's as early as in layout effects. Images aren't
/// there.
///
/// Returns nothing if there's no such view, or if it isn't called by JavaScript, which only
/// waits for a module's functions and not for its tasks.
pub fn with_rendered<T>(tag: i32, then: impl FnOnce(&Nested, &Context) -> T) -> Option<T> {
    let rendered = RENDERED.with_borrow(Clone::clone)?;
    let (view, size) = rendered.find(tag)?;
    Some(then(
        &view,
        &Context::new(size, 1.0, &view.nested, &*rendered),
    ))
}
