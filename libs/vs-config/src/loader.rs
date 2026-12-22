use std::env;
use std::ffi::{OsStr, OsString};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use clap::ArgMatches;

use crate::cli::{self, Env, Input};
use crate::de::DeError;
use crate::error::{Error, Origin, Result};
use crate::format;
#[cfg(feature = "lua")]
use crate::format::LuaSetup;
use crate::node::{Node, Value};
use crate::schema::{Config, Kind, Schema};

/// Load settings from process flags and environment variables, plus the file
/// named by `--config` when a file format is enabled.
///
/// Prints help or an error and exits when there is nothing to return.
pub fn parse<C: Config>() -> C {
    Loader::new().load()
}

/// Load settings as [`parse`] does, with a file underneath.
///
/// `--config` wins over `path`. With `None`, the file comes from the prefixed
/// `CONFIG` variable (such as `APP_CONFIG`) and then, with the `discovery`
/// feature, from the first `config.{lua,yaml,yml,json}` in the `.vs` directory.
/// A named file must exist. Finding none is fine.
pub fn parse_with_file<C: Config>(path: Option<&Path>) -> C {
    match path {
        Some(path) => Loader::new().files([path]).load(),
        None => Loader::new().discover().load(),
    }
}

/// Load settings from files alone, ordered from lowest to highest priority.
/// Rust defaults and validation still apply.
pub fn from_files<C: Config>(paths: impl IntoIterator<Item = impl Into<PathBuf>>) -> Result<C> {
    let loader = Loader::<C>::new().files(paths);
    let document = loader.read_files(&loader.files)?;
    finish(document, &[])
}

/// Loads settings with explicit file layers or replaced process inputs.
///
/// Priority is flags, environment, later files, earlier files, Rust defaults.
pub struct Loader<'a, C> {
    files: Vec<PathBuf>,
    discover: bool,
    args: Option<Vec<OsString>>,
    env: Option<Env>,
    #[cfg(feature = "lua")]
    lua_setup: Option<Box<LuaSetup<'a>>>,
    marker: PhantomData<fn(&'a ()) -> C>,
}

impl<C: Config> Default for Loader<'_, C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, C: Config> Loader<'a, C> {
    /// Use process flags and environment, and no file unless `--config` names one.
    pub fn new() -> Self {
        Self {
            files: Vec::new(),
            discover: false,
            args: None,
            env: None,
            #[cfg(feature = "lua")]
            lua_setup: None,
            marker: PhantomData,
        }
    }

    /// Merge these files in order, so later files win. All must exist.
    /// `--config` replaces the whole list.
    pub fn files(mut self, paths: impl IntoIterator<Item = impl Into<PathBuf>>) -> Self {
        self.files = paths.into_iter().map(Into::into).collect();
        self
    }

    /// Without explicit files, select one as [`parse_with_file`] does for `None`.
    pub fn discover(mut self) -> Self {
        self.discover = true;
        self
    }

    /// Replace the process arguments. The first item is the program name.
    pub fn args(mut self, args: impl IntoIterator<Item = impl Into<OsString>>) -> Self {
        self.args = Some(args.into_iter().map(Into::into).collect());
        self
    }

    /// Replace the process environment. `vs-dir` discovery still reads the real one.
    pub fn env<K: Into<OsString>, V: Into<OsString>>(
        mut self,
        vars: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        self.env = Some(
            vars.into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
        );
        self
    }

    /// Prepare the interpreter of each Lua file, for example by adding Rust
    /// userdata to its globals.
    #[cfg(feature = "lua")]
    pub fn lua_setup(mut self, setup: impl Fn(&mlua::Lua) -> mlua::Result<()> + 'a) -> Self {
        self.lua_setup = Some(Box::new(setup));
        self
    }

    /// Load settings, or print help or an error and exit.
    pub fn load(self) -> C {
        self.try_load().unwrap_or_else(|error| error.exit())
    }

    /// Load settings and return any failure. A `--help` request arrives as
    /// [`Error::Cli`]. [`Error::exit`] handles it like [`Self::load`].
    pub fn try_load(self) -> Result<C> {
        self.try_load_with_matches().map(|(config, _)| config)
    }

    /// Load settings and keep the matched CLI command for command routing.
    /// The settings hold the layered values. Matches reflect the parsed CLI.
    pub fn load_with_matches(self) -> (C, ArgMatches) {
        self.try_load_with_matches()
            .unwrap_or_else(|error| error.exit())
    }

    /// Load settings and keep the matched CLI command, returning errors to the caller.
    pub fn try_load_with_matches(mut self) -> Result<(C, ArgMatches)> {
        let args = self.args.take().unwrap_or_else(|| env::args_os().collect());
        let env = self.env.take().unwrap_or_else(|| env::vars_os().collect());

        let schema = C::__schema();
        let config_env = format!("{}CONFIG", schema.env_prefix());
        let shown_env = (self.discover && self.files.is_empty()).then_some(config_env.as_str());
        let inputs = cli::inputs(C::__schema())?;
        let matches = cli::matches(&schema, &inputs, args, shown_env)?;

        let files = match cli::config_path(&matches) {
            Some(path) => vec![path],
            None if shown_env.is_some() => find_file(env.get(OsStr::new(&config_env)))?,
            None => self.files.clone(),
        };
        let mut document = self.read_files(&files)?;
        cli::overlay(&mut document, &inputs, &env, &matches)?;
        let config = finish(document, &inputs)?;
        Ok((config, matches))
    }

    fn read_files(&self, paths: &[PathBuf]) -> Result<Node> {
        let schema = C::__schema();
        let mut document = Node::empty_map();
        for path in paths {
            let mut layer = format::read(
                path,
                #[cfg(feature = "lua")]
                self.lua_setup.as_deref(),
            )?;
            normalize(&schema, &mut layer);
            document.merge(layer);
        }
        Ok(document)
    }
}

fn find_file(env_path: Option<&OsString>) -> Result<Vec<PathBuf>> {
    if let Some(path) = env_path.filter(|path| !path.is_empty()) {
        return Ok(vec![path.into()]);
    }
    #[cfg(feature = "discovery")]
    if !format::SUFFIXES.is_empty() {
        let config = vs_dir::DirConfig::new(".vs").with_env("VS_DIR_BASE");
        let dir = vs_dir::DirLocator::new(config, Path::new("."))
            .and_then(|locator| locator.app_dir_path())
            .map_err(|error| Error::Discovery(format!("{error:#}")))?;
        for suffix in format::SUFFIXES {
            let path = dir.join("config").with_extension(suffix);
            let found = path
                .try_exists()
                .map_err(|error| Error::Discovery(format!("{}: {error}", path.display())))?;
            if found {
                return Ok(vec![path]);
            }
        }
    }
    Ok(Vec::new())
}

/// Give every layer the same keys, so aliases merge with the names they stand for.
fn normalize(schema: &Schema, node: &mut Node) {
    let Value::Map(map) = &mut node.value else {
        return;
    };
    for field in &schema.fields {
        for alias in field.aliases {
            // Both spellings in one file stay put for Serde to reject.
            if !map.contains_key(field.key) {
                if let Some(value) = map.remove(*alias) {
                    map.insert(field.key.to_owned(), value);
                }
            }
        }
        if let (Kind::Nested(nested), Some(node)) = (&field.kind, map.get_mut(field.key)) {
            normalize(&(nested.schema)(), node);
        }
    }
}

/// Put Rust defaults beneath the values that other sources supplied.
fn fill_defaults(schema: &Schema, node: &mut Node) -> Result<()> {
    if let Some(defaults) = schema.defaults {
        let mut base = defaults().map_err(Error::Defaults)?;
        base.merge(std::mem::replace(node, Node::empty_map()));
        *node = base;
    }
    let Value::Map(map) = &mut node.value else {
        return Ok(());
    };
    for field in &schema.fields {
        if let Some(text) = field.default {
            map.entry(field.key.to_owned()).or_insert_with(|| {
                let origin = Rc::new(Origin::Default);
                Node::new(Value::Text(text.to_owned()), &origin)
            });
        }
        if let Kind::Nested(nested) = &field.kind {
            if !nested.optional {
                map.entry(field.key.to_owned())
                    .or_insert_with(Node::empty_map);
            }
            if let Some(
                node @ Node {
                    value: Value::Map(_),
                    ..
                },
            ) = map.get_mut(field.key)
            {
                fill_defaults(&(nested.schema)(), node)?;
            }
        }
    }
    Ok(())
}

/// Turn the merged document into validated settings.
fn finish<C: Config>(mut document: Node, inputs: &[Input]) -> Result<C> {
    fill_defaults(&C::__schema(), &mut document)?;
    let config = C::deserialize(document).map_err(|error| describe(error, inputs))?;
    config.__validate().map_err(|error| Error::Validation {
        field: error.path.join("."),
        message: error.message,
    })?;
    Ok(config)
}

fn describe(mut error: DeError, inputs: &[Input]) -> Error {
    error.path.reverse();
    let field = error.path.join(".");
    if error.missing {
        let hint = inputs
            .iter()
            .find(|input| input.field() == field)
            .map(|input| input.sources().join(" or "))
            .filter(|sources| !sources.is_empty())
            .map_or(String::new(), |sources| format!(", set {sources}"));
        return Error::Missing { field, hint };
    }
    Error::Value {
        field,
        origin: error.origin.map(|origin| Origin::clone(&origin)),
        value: error.text,
        message: error.message,
    }
}
