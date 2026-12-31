//! Rust functions that apps can call from JavaScript.

use std::{
    any::Any,
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use serde::{Serialize, de::DeserializeOwned};

use crate::{
    emitter::{Emitter, Event},
    serialize,
    value::{self, Value},
};

/// Why a function failed. Most errors turn into it with `?`, and so do texts.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// Functions and events that JavaScript finds under a name, with
/// `TurboModuleRegistry.getEnforcing('Name')`:
///
/// ```
/// use std::fs;
/// use thinpane_native::Module;
///
/// fn files() -> Module {
///     Module::new("Files")
///         .function("isAbsolute", |path: String| Ok(path.starts_with('/')))
///         .task("read", |path: String| Ok(fs::read_to_string(path)?))
/// }
/// ```
///
/// They can take up to six arguments of any type that `serde` can deserialize, and return
/// any it can serialize. Arguments that JavaScript leaves out are like `null`, which is
/// `None` in Rust. When one fails, JavaScript gets an `Error` with its message.
///
/// Binary data is an `ArrayBuffer` in JavaScript and [`Bytes`](crate::Bytes) in Rust, while a `Vec<u8>`
/// is an array of numbers. Typed arrays, like `Uint8Array`, can be arguments too.
///
/// What the functions own is dropped when the app ends or reloads, once no task needs it.
/// A reloaded app gets a new module only after that, unless a task still runs.
pub struct Module {
    name: &'static str,
    functions: BTreeMap<&'static str, Function>,
    events: BTreeMap<&'static str, Arc<Event>>,
}

impl Module {
    /// If React Native has a module with this name, this one takes its place.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            functions: BTreeMap::new(),
            events: BTreeMap::new(),
        }
    }

    /// Adds a function that JavaScript waits for, so it has to be quick.
    pub fn function<Arguments>(
        self,
        name: &'static str,
        function: impl Callable<Arguments>,
    ) -> Self {
        self.add(name, function, false)
    }

    /// Adds a function that runs on another thread, while JavaScript has a promise.
    /// Several can run at the same time. Those that run when the user closes the app have a
    /// few seconds to finish.
    pub fn task<Arguments>(self, name: &'static str, function: impl Callable<Arguments>) -> Self {
        self.add(name, function, true)
    }

    /// Adds an event, which JavaScript listens to by calling this name with a function.
    /// It's usually like `onChange`.
    pub fn event<T>(mut self, name: &'static str, emitter: &Emitter<T>) -> Self {
        self.assert_free(name);
        self.events.insert(name, emitter.event());
        self
    }

    fn add<Arguments>(
        mut self,
        name: &'static str,
        function: impl Callable<Arguments>,
        is_task: bool,
    ) -> Self {
        self.assert_free(name);
        let function = Function {
            name: format!("{}.{name}", self.name),
            run: Arc::new(move |arguments| function.call(arguments)),
            is_task,
        };
        self.functions.insert(name, function);
        self
    }

    fn assert_free(&self, name: &str) {
        assert!(
            !self.functions.contains_key(name) && !self.events.contains_key(name),
            "{} has two of {name}",
            self.name
        );
    }

    #[doc(hidden)]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// By name.
    #[doc(hidden)]
    pub fn functions(&self) -> &BTreeMap<&'static str, Function> {
        &self.functions
    }

    /// By name.
    #[doc(hidden)]
    pub fn events(&self) -> &BTreeMap<&'static str, Arc<Event>> {
        &self.events
    }
}

/// One of a module's.
#[derive(Clone)]
pub struct Function {
    /// With the module's.
    name: String,
    run: Arc<dyn Fn(Vec<Value>) -> Result<Value, Failure> + Send + Sync>,
    is_task: bool,
}

impl Function {
    /// Whether it has to be called on another thread than JavaScript's.
    pub fn is_task(&self) -> bool {
        self.is_task
    }

    /// Returns what it did, or why it failed.
    pub fn call(&self, arguments: Vec<Value>) -> Result<Value, String> {
        let name = &self.name;
        // Nothing of the call is used after it panicked.
        match catch_unwind(AssertUnwindSafe(|| (self.run)(arguments))) {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(Failure::Argument(index, reason))) => {
                Err(format!("{name} can't use argument {}: {reason}", index + 1))
            }
            Ok(Err(Failure::Result(reason))) => Err(format!(
                "{name} returned what JavaScript can't have: {reason}"
            )),
            Ok(Err(Failure::Function(error))) => Err(error.to_string()),
            Err(panic) => Err(format!("{name} panicked: {}", panic_message(&*panic))),
        }
    }
}

/// What a panic that was caught said.
pub fn panic_message(panic: &(dyn Any + Send)) -> &str {
    if let Some(message) = panic.downcast_ref::<String>() {
        message
    } else {
        panic
            .downcast_ref::<&str>()
            .unwrap_or(&"for no known reason")
    }
}

/// Why a call failed.
pub enum Failure {
    /// The function can't take the argument with this index.
    Argument(usize, value::Error),
    Function(Error),
    Result(value::Error),
}

/// Functions that JavaScript can call.
pub trait Callable<Arguments>: Send + Sync + 'static {
    fn call(&self, arguments: Vec<Value>) -> Result<Value, Failure>;
}

macro_rules! callable {
    ($($index:literal $argument:ident $Argument:ident),*) => {
        impl<Run, Output, $($Argument),*> Callable<($($Argument,)*)> for Run
        where
            Run: Fn($($Argument),*) -> Result<Output, Error> + Send + Sync + 'static,
            Output: Serialize,
            $($Argument: DeserializeOwned,)*
        {
            #[allow(unused, reason = "it can have no arguments")]
            fn call(&self, arguments: Vec<Value>) -> Result<Value, Failure> {
                let mut arguments = arguments.into_iter();
                $(
                    let $argument = $Argument::deserialize(arguments.next().unwrap_or(Value::Null))
                        .map_err(|error| Failure::Argument($index, error))?;
                )*
                let output = self($($argument),*).map_err(Failure::Function)?;
                output.serialize(serialize::Serializer).map_err(Failure::Result)
            }
        }
    };
}

callable!();
callable!(0 a A);
callable!(0 a A, 1 b B);
callable!(0 a A, 1 b B, 2 c C);
callable!(0 a A, 1 b B, 2 c C, 3 d D);
callable!(0 a A, 1 b B, 2 c C, 3 d D, 4 e E);
callable!(0 a A, 1 b B, 2 c C, 3 d D, 4 e E, 5 f F);
