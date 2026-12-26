//! Turns other types into values for JavaScript.

use serde::ser::{self, Error as _, Serialize};

use crate::value::{Error, MAX_WHOLE, Value};

pub struct Serializer;

/// JavaScript would round a larger one without saying so.
fn whole(value: impl TryInto<i64>) -> Result<Value, Error> {
    value
        .try_into()
        .ok()
        .filter(|value| value.unsigned_abs() <= MAX_WHOLE as u64)
        .map(|value| Value::Number(value as f64))
        .ok_or_else(|| Error::custom("the number is too large"))
}

/// An object with one property.
fn variant(name: &str, content: Value) -> Value {
    Value::Object(vec![(name.to_owned(), content)])
}

impl ser::Serializer for Serializer {
    type Ok = Value;
    type Error = Error;
    type SerializeSeq = Items;
    type SerializeTuple = Items;
    type SerializeTupleStruct = Items;
    type SerializeTupleVariant = Items;
    type SerializeMap = Properties;
    type SerializeStruct = Properties;
    type SerializeStructVariant = Properties;

    fn serialize_bool(self, value: bool) -> Result<Value, Error> {
        Ok(Value::Boolean(value))
    }

    fn serialize_i8(self, value: i8) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_i16(self, value: i16) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_i32(self, value: i32) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_i64(self, value: i64) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_i128(self, value: i128) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_u8(self, value: u8) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_u16(self, value: u16) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_u32(self, value: u32) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_u64(self, value: u64) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_u128(self, value: u128) -> Result<Value, Error> {
        whole(value)
    }

    fn serialize_f32(self, value: f32) -> Result<Value, Error> {
        Ok(Value::Number(value.into()))
    }

    fn serialize_f64(self, value: f64) -> Result<Value, Error> {
        Ok(Value::Number(value))
    }

    fn serialize_char(self, value: char) -> Result<Value, Error> {
        Ok(Value::Text(value.to_string()))
    }

    fn serialize_str(self, value: &str) -> Result<Value, Error> {
        Ok(Value::Text(value.to_owned()))
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<Value, Error> {
        Ok(Value::Bytes(value.to_owned()))
    }

    fn serialize_none(self) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<Value, Error> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
    ) -> Result<Value, Error> {
        Ok(Value::Text(name.to_owned()))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<Value, Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        value: &T,
    ) -> Result<Value, Error> {
        Ok(variant(name, value.serialize(self)?))
    }

    fn serialize_seq(self, length: Option<usize>) -> Result<Items, Error> {
        Ok(Items {
            variant: None,
            values: Vec::with_capacity(length.unwrap_or_default()),
        })
    }

    fn serialize_tuple(self, length: usize) -> Result<Items, Error> {
        self.serialize_seq(Some(length))
    }

    fn serialize_tuple_struct(self, _: &'static str, length: usize) -> Result<Items, Error> {
        self.serialize_seq(Some(length))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        length: usize,
    ) -> Result<Items, Error> {
        Ok(Items {
            variant: Some(name),
            values: Vec::with_capacity(length),
        })
    }

    fn serialize_map(self, length: Option<usize>) -> Result<Properties, Error> {
        Ok(Properties {
            variant: None,
            key: String::new(),
            values: Vec::with_capacity(length.unwrap_or_default()),
        })
    }

    fn serialize_struct(self, _: &'static str, length: usize) -> Result<Properties, Error> {
        self.serialize_map(Some(length))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        length: usize,
    ) -> Result<Properties, Error> {
        Ok(Properties {
            variant: Some(name),
            key: String::new(),
            values: Vec::with_capacity(length),
        })
    }
}

/// The array so far.
pub struct Items {
    /// The one it's in.
    variant: Option<&'static str>,
    values: Vec<Value>,
}

impl Items {
    fn add<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.values.push(value.serialize(Serializer)?);
        Ok(())
    }

    fn finish(self) -> Value {
        let array = Value::Array(self.values);
        match self.variant {
            Some(name) => variant(name, array),
            None => array,
        }
    }
}

impl ser::SerializeSeq for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.add(value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}

impl ser::SerializeTuple for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.add(value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}

impl ser::SerializeTupleStruct for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.add(value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}

impl ser::SerializeTupleVariant for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        self.add(value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}

/// The object so far.
pub struct Properties {
    /// The one it's in.
    variant: Option<&'static str>,
    /// The next value's, if it's a map.
    key: String,
    values: Vec<(String, Value)>,
}

impl Properties {
    fn add<T: ?Sized + Serialize>(&mut self, name: &str, value: &T) -> Result<(), Error> {
        self.values
            .push((name.to_owned(), value.serialize(Serializer)?));
        Ok(())
    }

    fn finish(self) -> Value {
        let object = Value::Object(self.values);
        match self.variant {
            Some(name) => variant(name, object),
            None => object,
        }
    }
}

impl ser::SerializeMap for Properties {
    type Ok = Value;
    type Error = Error;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Error> {
        self.key = match key.serialize(Serializer)? {
            Value::Text(key) => key,
            Value::Number(key) => key.to_string(),
            _ => return Err(Error::custom("names of properties are texts or numbers")),
        };
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Error> {
        let key = std::mem::take(&mut self.key);
        self.add(&key, value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}

impl ser::SerializeStruct for Properties {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.add(name, value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}

impl ser::SerializeStructVariant for Properties {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.add(name, value)
    }

    fn end(self) -> Result<Value, Error> {
        Ok(self.finish())
    }
}
