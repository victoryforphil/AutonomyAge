use std::{fs, path::Path};

use mlua::{chunk::ChunkMode, Lua, MultiValue, Value};
use serde::de::DeserializeOwned;

use crate::{de::Input, Error, Result};

/// Execute trusted Lua source and deserialize the single returned table.
///
/// # Errors
/// Returns [`Error::Lua`] for script failures, [`Error::Return`] for an invalid
/// return value, or [`Error::Deserialize`] for invalid data or schema mismatches.
pub fn from_str<T: DeserializeOwned>(script: &str) -> Result<T> {
    load(script, "<inline>")
}

/// Read a trusted UTF-8 Lua file and deserialize it as in [`from_str`].
/// Relative paths used by Lua resolve from the process working directory.
///
/// # Errors
/// Returns [`Error::Read`] on file errors, otherwise the errors of [`from_str`].
pub fn from_file<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T> {
    let path = path.as_ref();
    let script = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    load(&script, &path.to_string_lossy())
}

fn load<T: DeserializeOwned>(script: &str, input: &str) -> Result<T> {
    let lua = Lua::new();
    let mut values = lua
        .load(script)
        .set_name(format!("@{input}"))
        .set_mode(ChunkMode::Text)
        .call::<MultiValue>(())
        .map_err(|source| Error::Lua {
            input: input.to_owned(),
            source,
        })?;

    if values.len() != 1 {
        return Err(Error::Return {
            input: input.to_owned(),
            actual: format!("{} values", values.len()),
        });
    }
    let value = values.pop_front().unwrap();
    if !matches!(value, Value::Table(_)) {
        return Err(Error::Return {
            input: input.to_owned(),
            actual: value.type_name().to_owned(),
        });
    }
    serde_path_to_error::deserialize(Input::new(value)).map_err(|source| Error::Deserialize {
        input: input.to_owned(),
        source,
    })
}
