//! Buffer partial documents so only the merged result needs to match the schema.

use std::path::Path;

use serde_value::Value;

use crate::{format::Format, text};

pub(crate) fn read<C: text::Consumer>(
    paths: &[impl AsRef<Path>],
    consumer: C,
    #[cfg(feature = "lua")] mut setup: impl FnMut(&mlua::Lua) -> mlua::Result<()>,
) -> Result<C::Output, C::Error> {
    let mut merged = Value::Map(Default::default());
    let mut names = Vec::with_capacity(paths.len());
    for path in paths {
        let path = path.as_ref();
        let format = Format::from_path(path)?;
        let (next, lua) = match format {
            #[cfg(feature = "lua")]
            Format::Lua => (crate::from_file_with(path, &mut setup)?, true),
            #[cfg(feature = "yaml")]
            Format::Yaml => (
                crate::text::yaml(path, crate::text::Typed::default())?,
                false,
            ),
            #[cfg(feature = "json")]
            Format::Json => (
                crate::text::json(path, crate::text::Typed::default())?,
                false,
            ),
        };
        merge(&mut merged, next, lua);
        names.push(path.to_string_lossy());
    }
    text::consume(consumer, &names.join(", "), merged)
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
