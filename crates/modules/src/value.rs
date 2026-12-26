use std::fmt::{self, Display};

use serde::de::{Expected, Unexpected};

/// The largest whole number that JavaScript can tell from the next.
pub const MAX_WHOLE: f64 = 9_007_199_254_740_991.0;

/// What JavaScript and Rust pass to each other.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Also `undefined`.
    Null,
    Boolean(bool),
    Number(f64),
    Text(String),
    /// An `ArrayBuffer`.
    Bytes(Vec<u8>),
    Array(Vec<Self>),
    /// In the order of its properties.
    Object(Vec<(String, Self)>),
}

/// Why a value can't be another type.
#[derive(Debug)]
pub struct Error(String);

impl Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl serde::de::Error for Error {
    fn custom<Message: Display>(message: Message) -> Self {
        Self(message.to_string())
    }

    /// With JavaScript's names for things.
    fn invalid_type(value: Unexpected, expected: &dyn Expected) -> Self {
        let value = match value {
            Unexpected::Unit => "null".to_owned(),
            Unexpected::Str(_) => "a string".to_owned(),
            Unexpected::Bytes(_) => "an `ArrayBuffer`".to_owned(),
            Unexpected::Seq => "an array".to_owned(),
            Unexpected::Map => "an object".to_owned(),
            Unexpected::Signed(number) => format!("the number {number}"),
            Unexpected::Float(number) => format!("the number {number}"),
            value => value.to_string(),
        };
        Self(format!("it's {value}, not {expected}"))
    }
}

impl serde::ser::Error for Error {
    fn custom<Message: Display>(message: Message) -> Self {
        Self(message.to_string())
    }
}
