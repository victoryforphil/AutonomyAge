use std::{collections::HashMap, ffi::OsString};

use clap::{builder::OsStringValueParser, Arg, ArgAction, ArgMatches};
use mlua::{IntoLua, Lua, Table, Value};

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
}

enum Scalar {
    String(String),
    Bool(bool),
    Integer(i64),
    Float(f64),
}

impl Scalar {
    fn parse(value: &str, kind: ValueKind) -> Result<Self, &'static str> {
        match kind {
            ValueKind::String => Ok(Self::String(value.to_owned())),
            ValueKind::Bool => value.parse().map(Self::Bool).map_err(|_| "true or false"),
            ValueKind::Integer(in_range) => value
                .parse()
                .ok()
                .filter(|value| in_range(*value))
                .map(Self::Integer)
                .ok_or("an integer in the field's range"),
            ValueKind::Float => value.parse().map(Self::Float).map_err(|_| "a number"),
        }
    }
}

impl IntoLua for Scalar {
    fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
        match self {
            Self::String(value) => value.into_lua(lua),
            Self::Bool(value) => Ok(Value::Boolean(value)),
            Self::Integer(value) => Ok(Value::Integer(value)),
            Self::Float(value) => Ok(Value::Number(value)),
        }
    }
}

pub(super) struct Override<'a> {
    field: &'a Field,
    values: Vec<Scalar>,
}

pub(super) fn collect<'a>(
    fields: &'a [Field],
    matches: &ArgMatches,
    vars: &HashMap<OsString, OsString>,
) -> Result<Vec<Override<'a>>, ConfigError> {
    let mut overrides = Vec::new();
    for field in fields {
        let parse = |value: &str, input: &str| {
            Scalar::parse(value, field.kind).map_err(|expected| ConfigError::InvalidValue {
                field: field.key,
                input: input.to_owned(),
                expected,
            })
        };
        let utf8_error = |input: &str| ConfigError::InvalidValue {
            field: field.key,
            input: input.to_owned(),
            expected: "UTF-8 text",
        };
        let values = if let Some(args) = matches.get_many::<OsString>(field.flag) {
            let input = format!("--{}", field.flag);
            args.map(|arg| parse(arg.to_str().ok_or_else(|| utf8_error(&input))?, &input))
                .collect::<Result<Vec<_>, _>>()?
        } else if let Some(env) = vars.get(std::ffi::OsStr::new(field.env)) {
            let value = env.to_str().ok_or_else(|| utf8_error(field.env))?;
            if field.list {
                if value.is_empty() {
                    Vec::new()
                } else {
                    value
                        .split(',')
                        .map(|item| parse(item, field.env))
                        .collect::<Result<Vec<_>, _>>()?
                }
            } else {
                vec![parse(value, field.env)?]
            }
        } else {
            continue;
        };
        overrides.push(Override { field, values });
    }
    Ok(overrides)
}

pub(super) fn apply(lua: &Lua, table: &Table, overrides: Vec<Override<'_>>) -> mlua::Result<()> {
    for Override { field, values } in overrides {
        let value = if field.list {
            Value::Table(lua.create_sequence_from(values)?)
        } else {
            values
                .into_iter()
                .next()
                .expect("scalar override has one value")
                .into_lua(lua)?
        };
        for alias in field.aliases {
            table.raw_set(*alias, Value::Nil)?;
        }
        table.raw_set(field.key, value)?;
    }
    Ok(())
}
