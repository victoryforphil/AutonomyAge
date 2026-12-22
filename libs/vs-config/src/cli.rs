use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::rc::Rc;

use clap::parser::ValueSource;
use clap::{value_parser, Arg, ArgAction, ArgMatches, Command};

use crate::error::{Error, Origin, Result};
use crate::format::SUFFIXES;
use crate::node::{Node, Value};
use crate::schema::{shouty, Kind, Name, Schema, Setting};

/// Argument id of the built-in flag. Field ids are Rust names, so they cannot match it.
const CONFIG_ID: &str = "--config";

/// The process inputs, replaceable for tests and embedding.
pub(crate) type Env = HashMap<OsString, OsString>;

/// One leaf setting with its generated names.
pub(crate) struct Input {
    /// File keys from the root to this field.
    path: Vec<&'static str>,
    name: &'static str,
    long: Option<String>,
    env: Option<String>,
    setting: Setting,
}

/// List every setting that accepts a flag or variable, checking for name clashes.
pub(crate) fn inputs(schema: Schema) -> Result<Vec<Input>> {
    let env_prefix = schema.env_prefix();
    let mut owners = HashMap::from([
        ("--help".to_owned(), "the built-in help".to_owned()),
        ("-h".to_owned(), "the built-in help".to_owned()),
        ("--config".to_owned(), "config file selection".to_owned()),
        (
            format!("{env_prefix}CONFIG"),
            "config file selection".to_owned(),
        ),
    ]);

    let mut inputs = Vec::new();
    collect(schema, &[], "", &env_prefix, &mut inputs);
    for input in &inputs {
        let flag = input.long.as_ref().map(|long| format!("--{long}"));
        let short = input.setting.short.map(|short| format!("-{short}"));
        for name in [flag, short, input.env.clone()].into_iter().flatten() {
            let field = format!("field {}", input.field());
            if let Some(first) = owners.insert(name.clone(), field.clone()) {
                return Err(Error::Conflict {
                    name,
                    first,
                    second: field,
                });
            }
        }
    }
    Ok(inputs)
}

fn collect(
    schema: Schema,
    path: &[&'static str],
    long_prefix: &str,
    env_prefix: &str,
    inputs: &mut Vec<Input>,
) {
    for field in schema.fields {
        let path = [path, &[field.key]].concat();
        match field.kind {
            Kind::FileOnly => {}
            Kind::Nested(nested) => {
                let (mut long, mut env) = (long_prefix.to_owned(), env_prefix.to_owned());
                let segment = nested.prefix.unwrap_or(field.name);
                if !segment.is_empty() {
                    long += &format!("{}-", segment.replace('_', "-"));
                    env += &format!("{}_", shouty(segment));
                }
                collect((nested.schema)(), &path, &long, &env, inputs);
            }
            Kind::Setting(setting) => inputs.push(Input {
                path,
                name: field.name,
                long: match setting.long {
                    Name::Auto => Some(format!("{long_prefix}{}", field.name.replace('_', "-"))),
                    Name::Exact(name) => Some(name.to_owned()),
                    Name::Off => None,
                },
                env: match setting.env {
                    Name::Auto => Some(format!("{env_prefix}{}", shouty(field.name))),
                    Name::Exact(name) => Some(name.to_owned()),
                    Name::Off => None,
                },
                setting,
            }),
        }
    }
}

impl Input {
    pub(crate) fn field(&self) -> String {
        self.path.join(".")
    }

    /// Ways to supply this setting outside a file, for messages.
    pub(crate) fn sources(&self) -> Vec<String> {
        let flag = self.has_arg().then(|| self.flag());
        flag.into_iter().chain(self.env.clone()).collect()
    }

    /// Without a flag name, a customized argument is positional.
    fn has_arg(&self) -> bool {
        self.long.is_some() || self.setting.short.is_some() || self.setting.arg.is_some()
    }

    fn flag(&self) -> String {
        match (&self.long, self.setting.short) {
            (Some(long), _) => format!("--{long}"),
            (None, Some(short)) => format!("-{short}"),
            (None, None) => format!("<{}>", shouty(self.name)),
        }
    }

    fn arg(&self) -> Arg {
        let setting = &self.setting;
        let mut notes = String::new();
        if let Some(env) = &self.env {
            notes += &format!(" [env: {env}]");
        }
        if let Some(default) = setting.default_help {
            notes += &format!(" [default: {default}]");
        }
        let (short_help, long_help) = help(setting.docs);

        let mut arg = Arg::new(self.field())
            .short(setting.short)
            .value_name(shouty(self.name))
            .help(format!("{short_help}{notes}").trim_start().to_owned())
            .action(if setting.list {
                ArgAction::Append
            } else {
                ArgAction::Set
            });
        if let Some(long) = &self.long {
            arg = arg.long(long);
        }
        if let Some(long_help) = long_help {
            arg = arg.long_help(format!("{long_help}\n\n{}", notes.trim_start()));
        }
        arg = if setting.switch {
            // `--flag` turns a switch on and `--flag=false` overrides a file.
            arg.value_name("true|false")
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("true")
        } else {
            arg.allow_negative_numbers(true)
        };
        match setting.arg {
            Some(customize) => customize(arg),
            None => arg,
        }
    }

    fn text(&self, raw: &OsStr, origin: &Rc<Origin>) -> Result<Node> {
        let text = raw.to_str().ok_or_else(|| Error::Value {
            field: self.field(),
            origin: Some(Origin::clone(origin)),
            value: Some(raw.to_string_lossy().into_owned()),
            message: "not valid UTF-8".to_owned(),
        })?;
        Ok(Node::new(Value::Text(text.to_owned()), origin))
    }
}

/// Parse argv. Help and syntax errors return before any other source is read.
/// `config_env` is shown in help when the variable can select a file.
pub(crate) fn matches(
    schema: &Schema,
    inputs: &[Input],
    args: Vec<OsString>,
    config_env: Option<&str>,
) -> Result<ArgMatches> {
    let (about, long_about) = help(schema.docs);
    let mut command = Command::new(schema.program).about(about);
    if let Some(long_about) = long_about {
        command = command.long_about(long_about);
    }
    command = command.args(
        inputs
            .iter()
            .filter(|input| input.has_arg())
            .map(Input::arg),
    );
    // Clap only lists arguments, so settings without a flag need their own section.
    let env_only: String = inputs
        .iter()
        .filter(|input| !input.has_arg())
        .filter_map(|input| Some((input.env.as_ref()?, help(input.setting.docs).0)))
        .map(|(env, docs)| format!("\n  {env}  {docs}").trim_end().to_owned())
        .collect();
    if !env_only.is_empty() {
        command = command.after_help(format!("Environment:{env_only}"));
    }
    if !SUFFIXES.is_empty() {
        let env = config_env.map_or(String::new(), |env| format!(" [env: {env}]"));
        command = command.arg(
            Arg::new(CONFIG_ID)
                .long("config")
                .value_name("FILE")
                .value_parser(value_parser!(PathBuf))
                .help(format!(
                    "Load settings from a file ({}){env}",
                    SUFFIXES.join(", ")
                )),
        );
    }
    if let Some(customize) = schema.command {
        command = customize(command);
    }
    Ok(command.try_get_matches_from(args)?)
}

/// The file named by `--config`.
pub(crate) fn config_path(matches: &ArgMatches) -> Option<PathBuf> {
    // The flag is undefined when every format is disabled.
    matches
        .try_get_one::<PathBuf>(CONFIG_ID)
        .ok()
        .flatten()
        .cloned()
}

/// Merge environment variables, then explicit flags, over the files.
pub(crate) fn overlay(
    document: &mut Node,
    inputs: &[Input],
    env: &Env,
    matches: &ArgMatches,
) -> Result<()> {
    for input in inputs {
        let id = input.field();
        // Defaults added through the `arg` hook are not explicit input.
        let explicit =
            input.has_arg() && matches.value_source(&id) == Some(ValueSource::CommandLine);
        let flags = explicit.then(|| matches.get_raw(&id)).flatten();

        let node = if let Some(values) = flags {
            let origin = Rc::new(Origin::Flag(input.flag()));
            let mut items = values
                .map(|value| input.text(value, &origin))
                .collect::<Result<Vec<_>>>()?;
            if input.setting.list || items.len() != 1 {
                Node::new(Value::List(items), &origin)
            } else {
                items.remove(0)
            }
        } else if let Some((name, value)) = input
            .env
            .as_ref()
            .and_then(|name| Some((name, env.get(OsStr::new(name))?)))
        {
            input.text(value, &Rc::new(Origin::Env(name.clone())))?
        } else {
            continue;
        };
        document.set(&input.path, node);
    }
    Ok(())
}

/// Split a doc comment into Clap's short help and, with several paragraphs, long help.
fn help(docs: &str) -> (String, Option<String>) {
    let paragraphs: Vec<String> = docs
        .split("\n\n")
        .map(|text| text.lines().map(str::trim).collect::<Vec<_>>().join(" "))
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect();
    let first = paragraphs.first().map_or("", String::as_str);
    let short = first.strip_suffix('.').unwrap_or(first).to_owned();
    (
        short,
        (paragraphs.len() > 1).then(|| paragraphs.join("\n\n")),
    )
}
