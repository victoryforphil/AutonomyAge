use std::collections::btree_map;
use std::fmt;
use std::rc::Rc;
use std::str::FromStr;
use std::vec;

use serde::de::value::{MapAccessDeserializer, StrDeserializer};
use serde::de::{DeserializeOwned, DeserializeSeed, Deserializer, IntoDeserializer};
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::forward_to_deserialize_any;

use crate::error::Origin;
use crate::node::{Node, Value};

/// A schema mismatch with the path and source of the rejected node.
#[derive(Debug, Default)]
pub struct DeError {
    pub message: String,
    /// Innermost key first.
    pub path: Vec<String>,
    pub missing: bool,
    pub origin: Option<Rc<Origin>>,
    pub text: Option<String>,
}

impl DeError {
    fn located(mut self, origin: &Option<Rc<Origin>>) -> Self {
        // A missing field belongs to no source, even inside a single-source map.
        if self.origin.is_none() && !self.missing {
            self.origin.clone_from(origin);
        }
        self
    }

    fn within(mut self, key: impl ToString) -> Self {
        self.path.push(key.to_string());
        self
    }
}

impl fmt::Display for DeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DeError {}

impl serde::de::Error for DeError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self {
            message: message.to_string(),
            ..Self::default()
        }
    }

    fn missing_field(field: &'static str) -> Self {
        Self {
            missing: true,
            path: vec![field.to_owned()],
            ..Self::default()
        }
    }
}

/// Parse a literal default when a config struct is used with plain Serde.
///
/// # Panics
/// Panics if the literal does not fit the field. The loaders report that as an
/// ordinary error instead, because they place literal defaults in the document.
pub fn from_default_text<T: DeserializeOwned>(text: &str) -> T {
    let node = Node::from(Value::Text(text.to_owned()));
    T::deserialize(node).unwrap_or_else(|error| panic!("invalid default '{text}': {error}"))
}

macro_rules! parse_text {
    ($($method:ident => $visit:ident,)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DeError> {
            self.parse_or_any(visitor, V::$visit)
        }
    )*};
}

impl Node {
    fn parse_or_any<'de, T, V>(
        self,
        visitor: V,
        visit: fn(V, T) -> Result<V::Value, DeError>,
    ) -> Result<V::Value, DeError>
    where
        T: FromStr<Err: fmt::Display>,
        V: Visitor<'de>,
    {
        let Value::Text(text) = &self.value else {
            return self.deserialize_any(visitor);
        };
        text.parse()
            .map_err(serde::de::Error::custom)
            .and_then(|value| visit(visitor, value))
            .map_err(|error: DeError| self.rejected(error))
    }

    fn rejected(&self, mut error: DeError) -> DeError {
        if let Value::Text(text) = &self.value {
            error.text.get_or_insert_with(|| text.clone());
        }
        error.located(&self.origin)
    }
}

impl<'de> IntoDeserializer<'de, DeError> for Node {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for Node {
    type Error = DeError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DeError> {
        let origin = self.origin;
        match self.value {
            Value::Null => visitor.visit_unit(),
            Value::Bool(value) => visitor.visit_bool(value),
            Value::Int(value) => visitor.visit_i64(value),
            Value::UInt(value) => visitor.visit_u64(value),
            Value::Float(value) => visitor.visit_f64(value),
            Value::String(value) => visitor.visit_string(value),
            Value::Text(text) => visitor.visit_str(&text).map_err(|mut error: DeError| {
                error.text = Some(text);
                error
            }),
            Value::List(items) => {
                let mut items = Items::new(items);
                visitor.visit_seq(&mut items).and_then(|value| {
                    // Fixed-size targets stop early and would drop the rest.
                    match items.iter.len() {
                        0 => Ok(value),
                        extra => Err(serde::de::Error::custom(format_args!(
                            "list has {extra} more items than expected"
                        ))),
                    }
                })
            }
            Value::Map(map) => visitor.visit_map(Entries::new(map)),
        }
        .map_err(|error| error.located(&origin))
    }

    parse_text! {
        deserialize_i8 => visit_i8,
        deserialize_i16 => visit_i16,
        deserialize_i32 => visit_i32,
        deserialize_i64 => visit_i64,
        deserialize_i128 => visit_i128,
        deserialize_u8 => visit_u8,
        deserialize_u16 => visit_u16,
        deserialize_u32 => visit_u32,
        deserialize_u64 => visit_u64,
        deserialize_u128 => visit_u128,
        deserialize_f32 => visit_f32,
        deserialize_f64 => visit_f64,
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DeError> {
        let Value::Text(text) = &self.value else {
            return self.deserialize_any(visitor);
        };
        match text.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => visitor.visit_bool(true),
            "false" | "0" | "no" | "off" => visitor.visit_bool(false),
            _ => Err(serde::de::Error::custom("expected true or false")),
        }
        .map_err(|error| self.rejected(error))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DeError> {
        match self.value {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, DeError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(mut self, visitor: V) -> Result<V::Value, DeError> {
        match &self.value {
            Value::Text(text) => {
                let items = match text.as_str() {
                    "" => Vec::new(),
                    text => text
                        .split(',')
                        .map(|item| Node {
                            value: Value::Text(item.to_owned()),
                            origin: self.origin.clone(),
                        })
                        .collect(),
                };
                self.value = Value::List(items);
            }
            // Lua writes empty lists and empty maps the same way.
            Value::Map(map)
                if map.is_empty()
                    && matches!(self.origin.as_deref(), Some(Origin::File(path))
                        if path.extension().is_some_and(|suffix| suffix == "lua")) =>
            {
                self.value = Value::List(Vec::new());
            }
            _ => {}
        }
        self.deserialize_any(visitor)
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, DeError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, DeError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, DeError> {
        match &self.value {
            Value::String(text) | Value::Text(text) => {
                let variant: StrDeserializer<DeError> = text.as_str().into_deserializer();
                visitor
                    .visit_enum(variant)
                    .map_err(|error| self.rejected(error))
            }
            Value::Map(map) => visitor
                .visit_enum(MapAccessDeserializer::new(Entries::new(map.clone())))
                .map_err(|error| self.rejected(error)),
            _ => self.deserialize_any(visitor),
        }
    }

    forward_to_deserialize_any! {
        char str string bytes byte_buf unit unit_struct map struct identifier ignored_any
    }
}

struct Items {
    iter: vec::IntoIter<Node>,
    index: usize,
}

impl Items {
    fn new(items: Vec<Node>) -> Self {
        Self {
            iter: items.into_iter(),
            index: 0,
        }
    }
}

impl<'de> SeqAccess<'de> for Items {
    type Error = DeError;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, DeError> {
        let Some(node) = self.iter.next() else {
            return Ok(None);
        };
        let index = self.index;
        self.index += 1;
        seed.deserialize(node)
            .map(Some)
            .map_err(|error| error.within(index))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.iter.len())
    }
}

struct Entries {
    iter: btree_map::IntoIter<String, Node>,
    value: Option<(String, Node)>,
}

impl Entries {
    fn new(map: crate::node::Map) -> Self {
        Self {
            iter: map.into_iter(),
            value: None,
        }
    }
}

impl<'de> MapAccess<'de> for Entries {
    type Error = DeError;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, DeError> {
        let Some((key, value)) = self.iter.next() else {
            return Ok(None);
        };
        // Text keys parse into whatever key type the map uses, such as `u16`.
        let parsed = seed
            .deserialize(Node::from(Value::Text(key.clone())))
            .map_err(|mut error| {
                error.text = None;
                error.located(&value.origin)
            })?;
        self.value = Some((key, value));
        Ok(Some(parsed))
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, DeError> {
        let (key, value) = self
            .value
            .take()
            .ok_or_else(|| serde::de::Error::custom("map value requested before its key"))?;
        seed.deserialize(value).map_err(|error| error.within(key))
    }
}
