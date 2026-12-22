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
    from_str_with(script, |_| Ok(()))
}

/// Configure a fresh Lua interpreter, execute trusted source, and deserialize
/// the single returned table.
///
/// `setup` runs once before Lua compiles or executes the script. Use it to
/// register Rust userdata and functions, for example with [`Lua::globals`].
///
/// # Errors
/// Returns [`Error::Setup`] if `setup` fails, otherwise the errors of [`from_str`].
pub fn from_str_with<T: DeserializeOwned>(
    script: &str,
    setup: impl FnOnce(&Lua) -> mlua::Result<()>,
) -> Result<T> {
    load(script, "<inline>", setup)
}

/// Read a trusted UTF-8 Lua file and deserialize it as in [`from_str`].
/// Relative paths used by Lua resolve from the process working directory.
///
/// # Errors
/// Returns [`Error::Read`] on file errors, otherwise the errors of [`from_str`].
pub fn from_file<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T> {
    from_file_with(path, |_| Ok(()))
}

/// Read a trusted UTF-8 Lua file and configure its fresh interpreter as in
/// [`from_str_with`]. `setup` runs after the file has been read successfully.
/// Relative paths used by Lua resolve from the process working directory.
///
/// # Errors
/// Returns [`Error::Read`] on file errors, otherwise the errors of [`from_str_with`].
pub fn from_file_with<T: DeserializeOwned>(
    path: impl AsRef<Path>,
    setup: impl FnOnce(&Lua) -> mlua::Result<()>,
) -> Result<T> {
    let path = path.as_ref();
    let script = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    load(&script, &path.to_string_lossy(), setup)
}

fn load<T: DeserializeOwned>(
    script: &str,
    input: &str,
    setup: impl FnOnce(&Lua) -> mlua::Result<()>,
) -> Result<T> {
    let lua = Lua::new();
    setup(&lua).map_err(|source| Error::Setup {
        input: input.to_owned(),
        source,
    })?;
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
