use proc_macro2::Span;
use syn::meta::ParseNestedMeta;
use syn::parse::{Parse, ParseStream, Parser};
use syn::{Attribute, Error, Expr, LitBool, LitChar, LitStr, Result, Token};

/// Arguments of `#[vs_config::config(...)]`.
#[derive(Default)]
pub struct StructOptions {
    pub env_prefix: Option<LitStr>,
    pub defaults: bool,
    pub validate: Option<Expr>,
    pub command: Option<Expr>,
}

impl Parse for StructOptions {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut options = Self::default();
        let parser = syn::meta::parser(|meta| {
            if meta.path.is_ident("env_prefix") {
                set(&mut options.env_prefix, &meta, meta.value()?.parse()?)
            } else if meta.path.is_ident("defaults") {
                options.defaults = true;
                Ok(())
            } else if meta.path.is_ident("validate") {
                set(&mut options.validate, &meta, meta.value()?.parse()?)
            } else if meta.path.is_ident("command") {
                set(&mut options.command, &meta, meta.value()?.parse()?)
            } else {
                Err(meta.error("expected env_prefix, defaults, validate, or command"))
            }
        });
        parser.parse2(input.parse()?)?;
        Ok(options)
    }
}

/// Arguments of `#[vs_config::field(...)]`.
#[derive(Default)]
pub struct FieldOptions {
    pub short: Option<Short>,
    pub long: Option<Name>,
    pub env: Option<Name>,
    pub default: Option<Fallback>,
    pub nested: bool,
    pub prefix: Option<LitStr>,
    pub file_only: bool,
    pub arg: Option<Expr>,
}

pub enum Short {
    FirstLetter,
    Exact(LitChar),
}

pub enum Name {
    Exact(LitStr),
    Off,
}

pub enum Fallback {
    /// The type's own `Default`.
    Type,
    Value(Expr),
}

impl FieldOptions {
    /// Remove and parse the `vs_config::field` attributes of one field.
    pub fn take(attrs: &mut Vec<Attribute>) -> Result<Self> {
        let mut options = Self::default();
        let mut kept = Vec::new();
        for attr in std::mem::take(attrs) {
            let path = &attr.path().segments;
            if path.len() == 2 && path[0].ident == "vs_config" && path[1].ident == "field" {
                attr.parse_nested_meta(|meta| options.parse(&meta))?;
            } else {
                kept.push(attr);
            }
        }
        *attrs = kept;
        Ok(options)
    }

    fn parse(&mut self, meta: &ParseNestedMeta) -> Result<()> {
        let has_value = meta.input.peek(Token![=]);
        if meta.path.is_ident("short") {
            let short = match has_value {
                true => Short::Exact(meta.value()?.parse()?),
                false => Short::FirstLetter,
            };
            set(&mut self.short, meta, short)
        } else if meta.path.is_ident("long") {
            set(&mut self.long, meta, name(meta)?)
        } else if meta.path.is_ident("env") {
            set(&mut self.env, meta, name(meta)?)
        } else if meta.path.is_ident("default") {
            let default = match has_value {
                true => Fallback::Value(meta.value()?.parse()?),
                false => Fallback::Type,
            };
            set(&mut self.default, meta, default)
        } else if meta.path.is_ident("nested") {
            self.nested = true;
            Ok(())
        } else if meta.path.is_ident("prefix") {
            set(&mut self.prefix, meta, meta.value()?.parse()?)
        } else if meta.path.is_ident("file_only") {
            self.file_only = true;
            Ok(())
        } else if meta.path.is_ident("arg") {
            set(&mut self.arg, meta, meta.value()?.parse()?)
        } else {
            Err(meta.error("expected short, long, env, default, nested, prefix, file_only, or arg"))
        }
    }

    /// Reject options that would have no effect on this kind of field.
    pub fn check(&self, span: Span) -> Result<()> {
        let names =
            self.short.is_some() || self.long.is_some() || self.env.is_some() || self.arg.is_some();
        let message = if self.nested && (names || self.default.is_some() || self.file_only) {
            "a nested field only accepts `prefix`; set other options inside the nested struct"
        } else if self.prefix.is_some() && !self.nested {
            "`prefix` requires `nested`"
        } else if self.file_only && names {
            "a `file_only` field has no flag or environment variable"
        } else {
            return Ok(());
        };
        Err(Error::new(span, message))
    }
}

fn name(meta: &ParseNestedMeta) -> Result<Name> {
    let value = meta.value()?;
    if value.peek(LitBool) {
        let enabled: LitBool = value.parse()?;
        if enabled.value {
            return Err(Error::new(enabled.span, "expected a name or `false`"));
        }
        return Ok(Name::Off);
    }
    value.parse().map(Name::Exact)
}

fn set<T>(slot: &mut Option<T>, meta: &ParseNestedMeta, value: T) -> Result<()> {
    match slot.replace(value) {
        Some(_) => Err(meta.error("duplicate option")),
        None => Ok(()),
    }
}
