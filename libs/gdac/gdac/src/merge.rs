//! Buffer partial documents so only the merged result needs to match the schema.

#[cfg(feature = "json")]
mod json;

use std::path::Path;

use serde_value::Value;

use crate::{format::Format, text};

#[cfg(feature = "config")]
pub(crate) fn defaults<T: Default + serde::Serialize>() -> crate::Result<Value> {
    serde_value::to_value(T::default())
        .map(document_value)
        .map_err(|error| crate::Error::Defaults(Box::new(error)))
}

// Treat Rust's option and newtype wrappers as the values a file would contain.
#[cfg(feature = "config")]
fn document_value(value: Value) -> Value {
    match value {
        Value::Option(Some(value)) | Value::Newtype(value) => document_value(*value),
        Value::Option(None) => Value::Unit,
        Value::Seq(items) => Value::Seq(items.into_iter().map(document_value).collect()),
        Value::Map(items) => Value::Map(
            items
                .into_iter()
                .map(|(key, value)| (key, document_value(value)))
                .collect(),
        ),
        value => value,
    }
}

pub(crate) fn read<C: text::Consumer>(
    paths: &[impl AsRef<Path>],
    defaults: Option<Value>,
    consumer: C,
    #[cfg(feature = "lua")] mut setup: impl FnMut(&mlua::Lua) -> mlua::Result<()>,
) -> Result<C::Output, C::Error> {
    let mut names = Vec::new();
    let mut merged = match defaults {
        Some(defaults) => {
            names.push("Rust defaults".into());
            defaults
        }
        None => Value::Map(Default::default()),
    };
    for path in paths {
        let path = path.as_ref();
        let (next, lua) = read_file(
            path,
            #[cfg(feature = "lua")]
            &mut setup,
        )?;
        merge(&mut merged, next, lua);
        names.push(path.to_string_lossy());
    }
    text::consume(consumer, &names.join(", "), merged)
}

fn read_file(
    path: &Path,
    #[cfg(feature = "lua")] setup: impl FnOnce(&mlua::Lua) -> mlua::Result<()>,
) -> crate::Result<(Value, bool)> {
    match Format::from_path(path)? {
        #[cfg(feature = "lua")]
        Format::Lua => Ok((crate::from_file_with(path, setup)?, true)),
        #[cfg(feature = "yaml")]
        Format::Yaml => Ok((text::yaml_layer(path)?, false)),
        #[cfg(feature = "json")]
        Format::Json => {
            let json::JsonValue(value) = text::json(path, text::Typed::default())?;
            Ok((value, false))
        }
    }
}

fn merge(base: &mut Value, next: Value, lua: bool) {
    match (base, next) {
        (Value::Map(base), Value::Map(next)) => {
            for (key, value) in next {
                merge(base.entry(key).or_insert(Value::Unit), value, lua);
            }
        }
        // Lua has one table type. The earlier list disambiguates an empty table.
        (Value::Seq(items), Value::Map(map)) if lua && map.is_empty() => {
            items.clear();
        }
        (base, next) => *base = next,
    }
}
