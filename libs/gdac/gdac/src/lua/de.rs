//! Lua's length operator only reports a sequence border. Inspect every key so
//! sparse arrays, mixed tables and maps requested as vectors cannot lose data.

use mlua::{Table, Value};
use serde::de::{
    value::{Error, MapAccessDeserializer, MapDeserializer, SeqDeserializer},
    Deserializer, Error as _, IntoDeserializer, Visitor,
};

pub(crate) struct Input<'a> {
    value: Value,
    parent: Option<&'a Ancestor<'a>>,
}

// Track only the current path: distinct fields may share the same Lua table.
struct Ancestor<'a> {
    table: &'a Table,
    parent: Option<&'a Ancestor<'a>>,
}

impl Input<'_> {
    pub(crate) fn new(value: Value) -> Self {
        Self {
            value,
            parent: None,
        }
    }
}

#[derive(PartialEq)]
enum Shape {
    Any,
    Map,
    Sequence,
    Enum,
}

impl Input<'_> {
    fn visit<'de, V: Visitor<'de>>(self, shape: Shape, visitor: V) -> Result<V::Value, Error> {
        let table = match self.value {
            Value::Boolean(v) => return visitor.visit_bool(v),
            Value::Integer(v) => return visitor.visit_i64(v),
            Value::Number(v) => return visitor.visit_f64(v),
            Value::String(v) => {
                let text = v.to_str().map_err(Error::custom)?;
                return if shape == Shape::Enum {
                    visitor.visit_enum(text.as_ref().into_deserializer())
                } else {
                    visitor.visit_str(&text)
                };
            }
            Value::Table(table) => table,
            other => {
                return Err(Error::custom(format!(
                    "unsupported Lua {}",
                    other.type_name()
                )))
            }
        };
        let mut ancestor = self.parent;
        let mut depth = 1;
        while let Some(node) = ancestor {
            if node.table == &table {
                return Err(Error::custom("recursive Lua table"));
            }
            depth += 1;
            if depth > 64 {
                return Err(Error::custom("Lua table nesting exceeds 64 levels"));
            }
            ancestor = node.parent;
        }
        let current = Ancestor {
            table: &table,
            parent: self.parent,
        };
        let child = |value| Input {
            value,
            parent: Some(&current),
        };
        let mut fields = Vec::new();
        let mut count = 0;
        let mut largest = 0;
        for pair in table.pairs::<Value, Value>() {
            let (key, value) = pair.map_err(Error::custom)?;
            match key {
                Value::String(_) => fields.push((child(key), child(value))),
                Value::Integer(i) if i > 0 => {
                    count += 1;
                    largest = largest.max(i);
                }
                _ => {
                    return Err(Error::custom(
                        "expected string keys or positive integer indices",
                    ))
                }
            }
        }
        if count > 0 && !fields.is_empty() {
            return Err(Error::custom("mixed string and integer keys"));
        }
        if count != largest {
            return Err(Error::custom(
                "sparse array: expected consecutive indices from 1",
            ));
        }
        if shape == Shape::Sequence && !fields.is_empty() {
            return Err(Error::custom("expected an array, got a map"));
        }
        if shape == Shape::Enum {
            if fields.len() != 1 {
                return Err(Error::custom("expected exactly one enum variant"));
            }
            let map = MapDeserializer::new(fields.into_iter());
            return visitor.visit_enum(MapAccessDeserializer::new(map));
        }
        if count > 0 || (fields.is_empty() && shape == Shape::Sequence) {
            if shape == Shape::Map {
                return Err(Error::custom("expected a map, got an array"));
            }
            let items = table
                .sequence_values::<Value>()
                .map(|v| v.map(child))
                .collect::<mlua::Result<Vec<_>>>()
                .map_err(Error::custom)?;
            SeqDeserializer::new(items.into_iter()).deserialize_any(visitor)
        } else {
            MapDeserializer::new(fields.into_iter()).deserialize_any(visitor)
        }
    }
}

impl<'de> IntoDeserializer<'de, Error> for Input<'_> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for Input<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.visit(Shape::Any, visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        // Assigning nil removes a table entry, so a present field is always Some.
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.visit(Shape::Sequence, visitor)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        len: usize,
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_tuple(len, visitor)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.visit(Shape::Map, visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.visit(Shape::Enum, visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct map identifier ignored_any
    }
}
