use std::{collections::BTreeMap, slice, sync::mpsc::channel};

use serde::{Deserialize, Serialize};
use thinpane_native::{Bytes, Emitter, Module, internal::Value};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Everything {
    is_on: bool,
    count: u8,
    size: f64,
    letter: char,
    name: Option<String>,
    pair: (i32, f32),
    numbers: Vec<i64>,
    by_id: BTreeMap<u32, Wrapped>,
    shapes: Vec<Shape>,
    nothing: (),
    data: Bytes,
}

#[derive(Debug, Serialize, Deserialize)]
struct Wrapped(String);

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Shape {
    Empty,
    Circle(f64),
    Line(f64, f64),
    Box { width: f64 },
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn numbers<const N: usize>(numbers: [f64; N]) -> Value {
    Value::Array(numbers.map(Value::Number).into())
}

fn object<const N: usize>(properties: [(&str, Value); N]) -> Value {
    Value::Object(
        properties
            .map(|(name, value)| (name.to_owned(), value))
            .into(),
    )
}

/// Calls the only function of a module.
fn call<const N: usize>(module: &Module, arguments: [Value; N]) -> Result<Value, String> {
    let (_, function) = module.functions().first_key_value().unwrap();
    function.call(arguments.into())
}

#[test]
fn passes_all_kinds_of_values() {
    let module = Module::new("Test").function("same", |all: Everything| Ok(all));
    let all = object([
        ("isOn", Value::Boolean(true)),
        ("count", Value::Number(255.0)),
        // Whole numbers are fine too.
        ("size", Value::Number(3.0)),
        ("letter", text("é")),
        ("name", Value::Null),
        ("pair", numbers([-1.0, 0.5])),
        ("numbers", numbers([9_007_199_254_740_991.0, -5.0])),
        ("byId", object([("7", text("seven")), ("10", text("ten"))])),
        (
            "shapes",
            Value::Array(vec![
                text("empty"),
                object([("circle", Value::Number(1.5))]),
                object([("line", numbers([1.0, 2.0]))]),
                object([("box", object([("width", Value::Number(4.0))]))]),
            ]),
        ),
        ("nothing", Value::Null),
        ("data", Value::Bytes(vec![0, 255])),
    ]);
    assert_eq!(call(&module, [all.clone()]), Ok(all));
}

#[test]
fn takes_arguments_like_javascript() {
    let module =
        Module::new("Test").function("add", |a: i32, b: Option<i32>| Ok(a + b.unwrap_or(100)));
    let [one, two] = [1.0, 2.0].map(Value::Number);
    let add = |arguments: &[Value]| {
        let function = &module.functions()["add"];
        function.call(arguments.to_vec())
    };
    assert_eq!(add(&[one.clone(), two.clone()]), Ok(Value::Number(3.0)));
    // Some can be missing, and too many don't matter.
    assert_eq!(add(slice::from_ref(&one)), Ok(Value::Number(101.0)));
    assert_eq!(add(&[one.clone(), Value::Null]), Ok(Value::Number(101.0)));
    assert_eq!(add(&[one.clone(), two, one]), Ok(Value::Number(3.0)));
}

#[test]
fn says_what_is_wrong() {
    let module = Module::new("Test").function("half", |_: bool, number: u8| {
        if number == 42 {
            panic!("not {number}");
        }
        if number % 2 == 1 {
            return Err("it's odd".into());
        }
        Ok(u64::from(number) << 60)
    });
    let half = |number| call(&module, [Value::Boolean(true), number]).unwrap_err();
    for (number, reason) in [
        (text("4"), "it's a string, not u8"),
        (Value::Null, "it's null, not u8"),
        (numbers([]), "it's an array, not u8"),
        (Value::Bytes(Vec::new()), "it's an `ArrayBuffer`, not u8"),
        (object([]), "it's an object, not u8"),
        (Value::Number(0.5), "it's the number 0.5, not u8"),
        (
            Value::Number(256.0),
            "invalid value: integer `256`, expected u8",
        ),
    ] {
        assert_eq!(
            half(number),
            format!("Test.half can't use argument 2: {reason}")
        );
    }
    assert_eq!(half(Value::Number(1.0)), "it's odd");
    assert_eq!(half(Value::Number(42.0)), "Test.half panicked: not 42");
    assert_eq!(
        half(Value::Number(2.0)),
        "Test.half returned what JavaScript can't have: the number is too large"
    );
}

#[test]
fn sends_events_until_the_app_ends() {
    let emitter = Emitter::new();
    let module = Module::new("Test").event("onChange", &emitter);
    let event = &module.events()["onChange"];
    let (sender, sent) = channel();

    // Nothing listens yet.
    emitter.emit(1).unwrap();
    event.connect(Box::new(move |value| sender.send(value).unwrap()));
    emitter.clone().emit(2).unwrap();
    let error = emitter.emit(u64::MAX).unwrap_err();
    assert_eq!(error.to_string(), "the number is too large");
    event.end();
    let error = emitter.emit(3).unwrap_err();
    assert_eq!(error.to_string(), "the app has ended");
    event.connect(Box::new(|_| panic!("it has ended")));
    assert!(emitter.emit(4).is_err());
    assert_eq!(sent.iter().collect::<Vec<_>>(), [Value::Number(2.0)]);
}

#[test]
#[should_panic = "Test has two of onChange"]
fn has_each_name_once() {
    Module::new("Test")
        .event("onChange", &Emitter::<()>::new())
        .function("onChange", || Ok(()));
}
