//! The modules an app has of its own.

use std::{collections::BTreeMap, vec};

use cxx::UniquePtr;
use modules::{Module, Value};

use crate::ffi::{ModuleFunction, Token, TokenKind, ValuePromise};

/// By name.
pub struct AppModules(BTreeMap<&'static str, Module>);

impl AppModules {
    pub fn new(modules: Vec<Module>) -> Self {
        let mut by_name = BTreeMap::new();
        for module in modules {
            let name = module.name();
            let old = by_name.insert(name, module);
            assert!(old.is_none(), "there are two modules called {name}");
        }
        Self(by_name)
    }

    pub fn has(&self, module: &str) -> bool {
        self.0.contains_key(module)
    }

    pub fn functions(&self, module: &str) -> Vec<ModuleFunction> {
        self.0[module]
            .functions()
            .iter()
            .map(|(name, function)| ModuleFunction {
                name: (*name).to_owned(),
                is_task: function.is_task(),
            })
            .collect()
    }

    pub fn call(
        &self,
        module: &str,
        function: &str,
        arguments: Vec<Token>,
    ) -> Result<Vec<Token>, String> {
        let result = self.0[module].functions()[function].call(to_values(arguments));
        result.map(to_tokens)
    }

    pub fn start(
        &self,
        module: &str,
        function: &str,
        arguments: Vec<Token>,
        promise: UniquePtr<ValuePromise>,
    ) {
        let function = self.0[module].functions()[function].clone();
        let mut promise = SendPromise(promise);
        blocking::unblock(move || {
            promise.settle(function.call(to_values(arguments)).map(to_tokens));
        })
        .detach();
    }
}

struct SendPromise(UniquePtr<ValuePromise>);

// SAFETY: it passes the value on to JavaScript's thread.
unsafe impl Send for SendPromise {}

impl SendPromise {
    fn settle(&mut self, result: Result<Vec<Token>, String>) {
        match result {
            Ok(value) => self.0.pin_mut().resolve(value),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// The values that follow each other.
fn to_values(tokens: Vec<Token>) -> Vec<Value> {
    let mut tokens = tokens.into_iter();
    let mut values = Vec::new();
    while let Some(token) = tokens.next() {
        values.push(to_value(token, &mut tokens));
    }
    values
}

/// Also takes what's in the value.
fn to_value(token: Token, rest: &mut vec::IntoIter<Token>) -> Value {
    fn next(rest: &mut vec::IntoIter<Token>) -> Token {
        rest.next().expect("C++ sends all of a value")
    }
    match token.kind {
        TokenKind::Boolean => Value::Boolean(token.number != 0.0),
        TokenKind::Number => Value::Number(token.number),
        TokenKind::Text => Value::Text(token.text),
        TokenKind::Array => {
            let items = (0..token.length).map(|_| to_value(next(rest), rest));
            Value::Array(items.collect())
        }
        TokenKind::Object => {
            let properties = (0..token.length).map(|_| {
                let name = next(rest).text;
                (name, to_value(next(rest), rest))
            });
            Value::Object(properties.collect())
        }
        _ => Value::Null,
    }
}

fn to_tokens(value: Value) -> Vec<Token> {
    let mut tokens = Vec::new();
    add(value, &mut tokens);
    tokens
}

fn add(value: Value, tokens: &mut Vec<Token>) {
    let token = |kind| Token {
        kind,
        number: 0.0,
        text: String::new(),
        length: 0,
    };
    let text = |text| Token {
        text,
        ..token(TokenKind::Text)
    };
    match value {
        Value::Null => tokens.push(token(TokenKind::Null)),
        Value::Boolean(value) => tokens.push(Token {
            number: value.into(),
            ..token(TokenKind::Boolean)
        }),
        Value::Number(number) => tokens.push(Token {
            number,
            ..token(TokenKind::Number)
        }),
        Value::Text(value) => tokens.push(text(value)),
        Value::Array(values) => {
            tokens.push(Token {
                length: values.len(),
                ..token(TokenKind::Array)
            });
            for value in values {
                add(value, tokens);
            }
        }
        Value::Object(properties) => {
            tokens.push(Token {
                length: properties.len(),
                ..token(TokenKind::Object)
            });
            for (name, value) in properties {
                tokens.push(text(name));
                add(value, tokens);
            }
        }
    }
}
