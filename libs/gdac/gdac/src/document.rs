use std::path::Path;

use mlua::{Lua, Table, Value};
use serde::Deserializer;

use crate::{de::Input, load, Result};

/// A returned Lua table that other Serde-based loaders can consume.
pub struct LuaDocument {
    table: Table,
    name: String,
    _lua: Lua,
}

impl LuaDocument {
    /// Evaluate a trusted Lua file to obtain its returned table.
    ///
    /// # Errors
    /// Fails if the file cannot be read, the script fails, or it does not
    /// return exactly one table.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_file_with(path, |_| Ok(()))
    }

    /// Evaluate a trusted Lua file after configuring its interpreter.
    ///
    /// # Errors
    /// Returns [`crate::Error::Setup`] if setup fails, or the errors of
    /// [`Self::from_file`].
    pub fn from_file_with(
        path: impl AsRef<Path>,
        setup: impl FnOnce(&Lua) -> mlua::Result<()>,
    ) -> Result<Self> {
        let path = path.as_ref();
        let script = load::read_script(path)?;
        let name = path.to_string_lossy().into_owned();
        let lua = Lua::new();
        let table = load::evaluate(&lua, &script, &name, setup)?;
        Ok(Self {
            table,
            name,
            _lua: lua,
        })
    }

    /// The document's path for diagnostics.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Borrow the document for a Serde deserialization pass.
    pub fn deserializer(&self) -> impl Deserializer<'_> + '_ {
        Input::new(Value::Table(self.table.clone()))
    }
}
