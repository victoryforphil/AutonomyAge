use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, ExprLit, Lit, Meta, Result, Token};

/// The Serde attributes that change how settings map to file keys.
#[derive(Default)]
pub struct SerdeAttrs {
    pub rename: Option<String>,
    pub rename_all: Option<String>,
    pub aliases: Vec<String>,
    pub has_default: bool,
    pub has_crate: bool,
    /// The field is never deserialized.
    pub skip: bool,
    pub flatten: bool,
    /// The field uses `with` or `deserialize_with`.
    pub custom: bool,
}

impl SerdeAttrs {
    pub fn parse(attrs: &[Attribute]) -> Result<Self> {
        let mut found = Self::default();
        for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
            for meta in attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)? {
                let name = meta.path().get_ident().map(ToString::to_string);
                match name.as_deref().unwrap_or_default() {
                    "rename" => found.rename = deserialize_name(&meta)?,
                    "rename_all" => found.rename_all = deserialize_name(&meta)?,
                    "alias" => found.aliases.extend(text(&meta)),
                    "default" => found.has_default = true,
                    "crate" => found.has_crate = true,
                    "skip" | "skip_deserializing" => found.skip = true,
                    "flatten" => found.flatten = true,
                    "with" | "deserialize_with" => found.custom = true,
                    _ => {}
                }
            }
        }
        Ok(found)
    }

    /// Serde's file key for `field` when `self` holds the struct's attributes.
    pub fn key(&self, field: &str) -> String {
        let words = || field.split('_');
        match self.rename_all.as_deref() {
            Some("UPPERCASE" | "SCREAMING_SNAKE_CASE") => field.to_ascii_uppercase(),
            Some("PascalCase") => words().map(capitalize).collect(),
            Some("camelCase") => {
                let pascal: String = words().map(capitalize).collect();
                pascal[..1].to_ascii_lowercase() + &pascal[1..]
            }
            Some("kebab-case") => field.replace('_', "-"),
            Some("SCREAMING-KEBAB-CASE") => field.to_ascii_uppercase().replace('_', "-"),
            _ => field.to_owned(),
        }
    }
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// Read `rename = "x"` or the `deserialize` half of `rename(...)`.
fn deserialize_name(meta: &Meta) -> Result<Option<String>> {
    let Meta::List(list) = meta else {
        return Ok(text(meta));
    };
    let names = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
    Ok(names
        .iter()
        .find(|name| name.path().is_ident("deserialize"))
        .and_then(text))
}

fn text(meta: &Meta) -> Option<String> {
    match meta {
        Meta::NameValue(meta) => match &meta.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) => Some(text.value()),
            _ => None,
        },
        _ => None,
    }
}
