use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use serde::de::{Deserialize, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde::Serialize;

use crate::error::Origin;

pub(crate) type Map = BTreeMap<String, Node>;

/// One value in the merged document. Every source becomes a tree of nodes, so
/// precedence is just the order in which the trees are merged.
#[derive(Clone, Debug)]
pub struct Node {
    pub(crate) value: Value,
    /// `None` for maps assembled from several sources.
    pub(crate) origin: Option<Rc<Origin>>,
}

#[derive(Clone, Debug)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    String(String),
    /// Text from a flag, variable, or literal default. The field's type decides
    /// how it is parsed.
    Text(String),
    List(Vec<Node>),
    Map(Map),
}

impl Node {
    pub(crate) fn new(value: Value, origin: &Rc<Origin>) -> Self {
        Self {
            value,
            origin: Some(origin.clone()),
        }
    }

    pub(crate) fn empty_map() -> Self {
        Value::Map(Map::new()).into()
    }

    /// Record where a parsed document came from.
    pub(crate) fn stamp(&mut self, origin: &Rc<Origin>) {
        self.origin = Some(origin.clone());
        match &mut self.value {
            Value::List(items) => items.iter_mut().for_each(|item| item.stamp(origin)),
            Value::Map(map) => map.values_mut().for_each(|item| item.stamp(origin)),
            _ => {}
        }
    }

    /// Merge maps by key. Any other pairing takes the overlay.
    pub(crate) fn merge(&mut self, overlay: Node) {
        match (&mut self.value, overlay.value) {
            (Value::Map(base), Value::Map(map)) => {
                if self.origin != overlay.origin {
                    self.origin = None;
                }
                for (key, value) in map {
                    match base.entry(key) {
                        Entry::Occupied(mut entry) => entry.get_mut().merge(value),
                        Entry::Vacant(entry) => {
                            entry.insert(value);
                        }
                    }
                }
            }
            (_, value) => {
                self.value = value;
                self.origin = overlay.origin;
            }
        }
    }

    /// Replace the value at `path`, creating maps on the way.
    pub(crate) fn set(&mut self, path: &[&str], node: Node) {
        let overlay = path.iter().rev().fold(node, |node, key| {
            Value::Map(Map::from([((*key).to_owned(), node)])).into()
        });
        self.merge(overlay);
    }
}

impl From<Value> for Node {
    fn from(value: Value) -> Self {
        Self {
            value,
            origin: None,
        }
    }
}

/// Convert a Rust value to a document.
pub fn to_node<T: Serialize>(value: &T) -> Result<Node, String> {
    let value = serde_value::to_value(value).map_err(|error| error.to_string())?;
    let mut node = Node::deserialize(value).map_err(|error| error.to_string())?;
    node.stamp(&Rc::new(Origin::Default));
    Ok(node)
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor).map(Node::from)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a configuration value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Int(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(Value::UInt(value))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(Value::Float(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, value: D) -> Result<Value, D::Error> {
        value.deserialize_any(self)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, value: D) -> Result<Value, D::Error> {
        value.deserialize_any(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = access.next_element()? {
            items.push(item);
        }
        Ok(Value::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut map = Map::new();
        while let Some((key, value)) = access.next_entry::<Node, Node>()? {
            // Formats disagree on key types, so `80` and `"80"` must merge.
            let key = match key.value {
                Value::Bool(key) => key.to_string(),
                Value::Int(key) => key.to_string(),
                Value::UInt(key) => key.to_string(),
                Value::Float(key) => key.to_string(),
                Value::String(key) => key,
                _ => return Err(A::Error::custom("map keys must be scalar values")),
            };
            if map.contains_key(&key) {
                return Err(A::Error::custom(format_args!("duplicate key `{key}`")));
            }
            map.insert(key, value);
        }
        Ok(Value::Map(map))
    }
}
