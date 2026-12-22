mod de;
#[cfg(feature = "config")]
mod document;

use std::path::Path;

use mlua::{chunk::ChunkMode, Lua, MultiValue, Table, Value};
use serde::de::DeserializeOwned;

use self::de::Input;
use crate::{load, Error, Result};

#[cfg(feature = "config")]
pub(crate) use document::LuaDocument;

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
    evaluate_as(script, "<inline>", setup)
}

/// Read a trusted UTF-8 Lua file, whatever its suffix, and configure its fresh
/// interpreter as in [`from_str_with`]. `setup` runs after the file has been read.
/// Relative paths used by Lua resolve from the process working directory.
///
/// # Errors
/// Returns [`Error::Read`] on file errors, otherwise the errors of [`from_str_with`].
pub fn from_file_with<T: DeserializeOwned>(
    path: impl AsRef<Path>,
    setup: impl FnOnce(&Lua) -> mlua::Result<()>,
) -> Result<T> {
    let path = path.as_ref();
    let script = load::read_text(path)?;
    evaluate_as(&script, &path.to_string_lossy(), setup)
}

fn evaluate_as<T: DeserializeOwned>(
    script: &str,
    input: &str,
    setup: impl FnOnce(&Lua) -> mlua::Result<()>,
) -> Result<T> {
    let lua = Lua::new();
    let table = evaluate(&lua, script, input, setup)?;
    deserialize(table, input)
}

fn evaluate(
    lua: &Lua,
    script: &str,
    input: &str,
    setup: impl FnOnce(&Lua) -> mlua::Result<()>,
) -> Result<Table> {
    setup(lua).map_err(|source| Error::Setup {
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

    let actual = match values.len() {
        1 => match values.pop_front().unwrap() {
            Value::Table(table) => return Ok(table),
            value => value.type_name().to_owned(),
        },
        count => format!("{count} values"),
    };
    Err(Error::Return {
        input: input.to_owned(),
        actual,
    })
}

fn deserialize<T: DeserializeOwned>(table: Table, input: &str) -> Result<T> {
    serde_path_to_error::deserialize(Input::new(Value::Table(table))).map_err(|source| {
        Error::Deserialize {
            input: input.to_owned(),
            source,
        }
    })
}
