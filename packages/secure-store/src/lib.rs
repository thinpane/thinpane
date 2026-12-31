//! What `@thinpane/secure-store` does in Rust. JavaScript checks keys and values, and calls one
//! function after the other.

mod store;

use serde::Serialize;
use thinpane_native::{Module, Native, app_id};

use store::{Error, Problem};

pub fn native() -> Native {
    let module = Module::new("ThinpaneSecureStore")
        .task("isAvailable", || Ok(store::is_available()))
        .task("get", |key: String| {
            Ok(Outcome::from(store::get(app_id(), &key)))
        })
        .task("set", |key: String, value: String| {
            Ok(Outcome::from(store::set(app_id(), &key, &value)))
        })
        .task("delete", |key: String| {
            Ok(Outcome::from(store::delete(app_id(), &key)))
        });
    Native {
        modules: vec![module],
        ..Native::default()
    }
}

/// Errors of modules only have a message, so JavaScript makes those with a code from this.
#[derive(Serialize)]
struct Outcome<T> {
    value: Option<T>,
    error: Option<CodedError>,
}

#[derive(Serialize)]
struct CodedError {
    code: &'static str,
    message: String,
}

impl<T> From<Result<T, Error>> for Outcome<T> {
    fn from(result: Result<T, Error>) -> Self {
        match result {
            Ok(value) => Self {
                value: Some(value),
                error: None,
            },
            Err(error) => Self {
                value: None,
                error: Some(CodedError {
                    code: match error.problem {
                        Problem::Unavailable => "ERR_SECURE_STORE_UNAVAILABLE",
                        Problem::Cancelled => "ERR_SECURE_STORE_CANCELLED",
                        Problem::Other => "ERR_SECURE_STORE",
                    },
                    message: error.message,
                }),
            },
        }
    }
}
