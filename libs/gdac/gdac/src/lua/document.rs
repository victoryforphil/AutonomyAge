use std::path::Path;

use mlua::{Lua, Table, Value};
use serde::Deserializer;

use super::{de::Input, evaluate};
use crate::{load, Result};

/// A returned Lua table that other Serde-based loaders can consume.
pub(crate) struct LuaDocument {
    table: Table,
    name: String,
    _lua: Lua,
}

impl LuaDocument {
    /// Evaluate a trusted Lua file after configuring its interpreter.
    pub(crate) fn from_file_with(
        path: impl AsRef<Path>,
        setup: impl FnOnce(&Lua) -> mlua::Result<()>,
    ) -> Result<Self> {
        let path = path.as_ref();
        let script = load::read_text(path)?;
        let name = path.to_string_lossy().into_owned();
        let lua = Lua::new();
        let table = evaluate(&lua, &script, &name, setup)?;
        Ok(Self {
            table,
            name,
            _lua: lua,
        })
    }

    /// The document's path for diagnostics.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Borrow the document for a Serde deserialization pass.
    pub(crate) fn deserializer(&self) -> impl Deserializer<'_> + '_ {
        Input::new(Value::Table(self.table.clone()))
    }
}
