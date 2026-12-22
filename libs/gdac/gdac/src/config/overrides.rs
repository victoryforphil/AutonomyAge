use std::{
    collections::HashMap,
    ffi::{OsStr, OsString},
};

use clap::{builder::OsStringValueParser, Arg, ArgAction, ArgMatches};
use mlua::{Lua, Table, Value};

use super::ConfigError;

#[doc(hidden)]
pub struct Field {
    pub key: &'static str,
    pub aliases: &'static [&'static str],
    pub flag: &'static str,
    pub env: &'static str,
    pub help: &'static str,
    pub kind: ValueKind,
    pub list: bool,
}

#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum ValueKind {
    String,
    Bool,
    Integer(fn(i64) -> bool),
    Float,
}

impl Field {
    pub(super) fn argument(&self) -> Arg {
        let argument = Arg::new(self.flag)
            .long(self.flag)
            .help(self.help)
            .value_parser(OsStringValueParser::new())
            .allow_negative_numbers(matches!(
                self.kind,
                ValueKind::Integer(_) | ValueKind::Float
            ));
        if self.list {
            argument.action(ArgAction::Append)
        } else if matches!(self.kind, ValueKind::Bool) {
            argument
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("true")
        } else {
            argument
        }
    }

    fn parse(&self, lua: &Lua, input: &str, value: &str) -> Result<Value, ConfigError> {
        let invalid = |expected| ConfigError::InvalidValue {
            input: input.to_owned(),
            field: self.key,
            expected,
        };
        match self.kind {
            ValueKind::String => lua
                .create_string(value)
                .map(Value::String)
                .map_err(|source| ConfigError::Override {
                    input: input.to_owned(),
                    source,
                }),
            ValueKind::Bool => value
                .parse()
                .map(Value::Boolean)
                .map_err(|_| invalid("true or false")),
            ValueKind::Integer(in_range) => value
                .parse()
                .ok()
                .filter(|value| in_range(*value))
                .map(Value::Integer)
                .ok_or_else(|| invalid("an integer in the field's range")),
            ValueKind::Float => value
                .parse()
                .map(Value::Number)
                .map_err(|_| invalid("a number")),
        }
    }
}

pub(super) fn collect(
    lua: &Lua,
    fields: &'static [Field],
    matches: &ArgMatches,
    vars: &HashMap<OsString, OsString>,
) -> Result<Vec<(&'static Field, Value)>, ConfigError> {
    let mut overrides = Vec::new();
    for field in fields {
        let utf8_error = |input: &str| ConfigError::InvalidValue {
            field: field.key,
            input: input.to_owned(),
            expected: "UTF-8 text",
        };
        let (input, values) = if let Some(args) = matches.get_many::<OsString>(field.flag) {
            let input = format!("--{}", field.flag);
            let values = args
                .map(|arg| arg.to_str().ok_or_else(|| utf8_error(&input)))
                .collect::<Result<Vec<_>, _>>()?;
            (input, values)
        } else if let Some(env) = vars.get(OsStr::new(field.env)) {
            let text = env.to_str().ok_or_else(|| utf8_error(field.env))?;
            let values = if !field.list {
                vec![text]
            } else if text.is_empty() {
                Vec::new()
            } else {
                text.split(',').collect()
            };
            (field.env.to_owned(), values)
        } else {
            continue;
        };
        let value = if field.list {
            let values = values
                .into_iter()
                .map(|item| field.parse(lua, &input, item))
                .collect::<Result<Vec<_>, _>>()?;
            Value::Table(
                lua.create_sequence_from(values)
                    .map_err(|source| ConfigError::Override { input, source })?,
            )
        } else {
            field.parse(lua, &input, values[0])?
        };
        overrides.push((field, value));
    }
    Ok(overrides)
}

pub(super) fn apply(table: &Table, overrides: Vec<(&Field, Value)>) -> mlua::Result<()> {
    for (field, value) in overrides {
        for alias in field.aliases {
            table.raw_set(*alias, Value::Nil)?;
        }
        table.raw_set(field.key, value)?;
    }
    Ok(())
}
