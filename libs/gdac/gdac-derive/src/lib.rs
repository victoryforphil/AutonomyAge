use std::collections::HashSet;

use heck::{ToKebabCase, ToShoutySnakeCase};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use proc_macro_crate::{crate_name, FoundCrate};
use quote::{format_ident, quote};
use syn::{
    ext::IdentExt, parse_macro_input, punctuated::Punctuated, Attribute, Data, DeriveInput, Error,
    Expr, Field, Fields, GenericArgument, Lit, LitStr, Meta, PathArguments, Result, Token, Type,
};

/// Add Serde deserialization and GDAC's configuration metadata to a struct.
#[proc_macro_attribute]
pub fn config(args: TokenStream, input: TokenStream) -> TokenStream {
    let args = Tokens::from(args);
    let item = parse_macro_input!(input as DeriveInput);
    expand_config(args, item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Generate source metadata for a struct that implements `serde::Deserialize`.
#[proc_macro_derive(Config, attributes(gdac, serde))]
pub fn derive_config(input: TokenStream) -> TokenStream {
    let item = parse_macro_input!(input as DeriveInput);
    expand_derive(&item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn gdac_path() -> Result<Tokens> {
    match crate_name("gdac").map_err(|error| Error::new(proc_macro2::Span::call_site(), error))? {
        FoundCrate::Itself => Ok(quote!(::gdac)),
        FoundCrate::Name(name) => {
            let ident = format_ident!("{name}");
            Ok(quote!(::#ident))
        }
    }
}

fn expand_config(args: Tokens, item: DeriveInput) -> Result<Tokens> {
    let gdac = gdac_path()?;
    let serde_path = format!("{}::serde", gdac.to_string().replace(' ', ""));
    Ok(quote! {
        #[derive(#gdac::serde::Deserialize, #gdac::Config)]
        #[serde(crate = #serde_path)]
        #[gdac(#args)]
        #item
    })
}

fn expand_derive(item: &DeriveInput) -> Result<Tokens> {
    let gdac = gdac_path()?;
    let ident = &item.ident;
    let Data::Struct(data) = &item.data else {
        return Err(Error::new_spanned(
            ident,
            "GDAC Config requires a struct with named fields",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new_spanned(
            ident,
            "GDAC Config requires named fields",
        ));
    };
    let name = ident.unraw().to_string().to_kebab_case();
    let about = docs(&item.attrs);
    let mut prefix = format!("{}_", name.to_shouty_snake_case());
    for attr in item
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("gdac"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("env_prefix") {
                prefix = meta.value()?.parse::<LitStr>()?.value();
                Ok(())
            } else {
                Err(meta.error("expected env_prefix = \"APP_\""))
            }
        })?;
    }
    let serde = serde_attrs(&item.attrs)?;
    let rename_all = serde_name(&serde, "rename_all")?;
    let mut flags = HashSet::from(["config".to_owned(), "help".to_owned()]);
    let mut metadata = Vec::new();
    for field in &fields.named {
        if let Some(tokens) =
            field_metadata(field, &gdac, &prefix, rename_all.as_deref(), &mut flags)?
        {
            metadata.push(tokens);
        }
    }
    let mut generics = item.generics.clone();
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(Self: #gdac::serde::de::DeserializeOwned));
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics #gdac::Config for #ident #ty_generics #where_clause {
            const NAME: &'static str = #name;
            const ABOUT: &'static str = #about;
            const FIELDS: &'static [#gdac::Field] = &[#(#metadata),*];
        }
    })
}

fn field_metadata(
    field: &Field,
    gdac: &Tokens,
    prefix: &str,
    rename_all: Option<&str>,
    flags: &mut HashSet<String>,
) -> Result<Option<Tokens>> {
    let mut skip = false;
    for attr in field
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("gdac"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip") {
                skip = true;
                Ok(())
            } else {
                Err(meta.error("expected skip"))
            }
        })?;
    }
    let serde = serde_attrs(&field.attrs)?;
    if skip
        || serde.iter().any(|meta| {
            ["skip", "skip_deserializing", "flatten"]
                .iter()
                .any(|name| meta.path().is_ident(name))
        })
    {
        return Ok(None);
    }
    let Some((kind, list)) = value_kind(&field.ty, gdac) else {
        return Ok(None);
    };
    let ident = field.ident.as_ref().expect("named field");
    let name = ident.unraw().to_string();
    let key = serde_name(&serde, "rename")?.unwrap_or_else(|| rename_field(&name, rename_all));
    let aliases: Vec<_> = serde
        .iter()
        .filter_map(|meta| string_value(meta, "alias"))
        .collect();
    let flag = name.to_kebab_case();
    if !flags.insert(flag.clone()) {
        return Err(Error::new_spanned(
            ident,
            format!("--{flag} conflicts with another flag; use #[gdac(skip)]"),
        ));
    }
    let env = format!("{prefix}{}", name.to_shouty_snake_case());
    let help = format!("{} [env: {env}]", docs(&field.attrs))
        .trim_start()
        .to_owned();
    Ok(Some(quote! {
        #gdac::Field {
            key: #key, aliases: &[#(#aliases),*], flag: #flag, env: #env,
            help: #help, kind: #kind, list: #list,
        }
    }))
}

fn serde_attrs(attrs: &[Attribute]) -> Result<Vec<Meta>> {
    let mut result = Vec::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        result.extend(attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?);
    }
    Ok(result)
}

fn string_value(meta: &Meta, key: &str) -> Option<String> {
    if let Meta::NameValue(value) = meta {
        if value.path.is_ident(key) {
            if let Expr::Lit(expr) = &value.value {
                if let Lit::Str(text) = &expr.lit {
                    return Some(text.value());
                }
            }
        }
    }
    None
}

fn serde_name(attrs: &[Meta], key: &str) -> Result<Option<String>> {
    for meta in attrs.iter().filter(|meta| meta.path().is_ident(key)) {
        if let Meta::List(list) = meta {
            let values = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
            if let Some(name) = values
                .iter()
                .find_map(|meta| string_value(meta, "deserialize"))
            {
                return Ok(Some(name));
            }
        } else if let Some(name) = string_value(meta, key) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

fn rename_field(name: &str, rule: Option<&str>) -> String {
    let mut result = String::new();
    match rule {
        Some("UPPERCASE" | "SCREAMING_SNAKE_CASE") => name.to_ascii_uppercase(),
        Some("kebab-case") => name.replace('_', "-"),
        Some("SCREAMING-KEBAB-CASE") => name.replace('_', "-").to_ascii_uppercase(),
        Some(rule @ ("PascalCase" | "camelCase")) => {
            let mut uppercase = rule == "PascalCase";
            for c in name.chars() {
                if c == '_' {
                    uppercase = true;
                } else {
                    result.push(if uppercase { c.to_ascii_uppercase() } else { c });
                    uppercase = false;
                }
            }
            result
        }
        _ => name.to_owned(),
    }
}

fn value_kind(ty: &Type, gdac: &Tokens) -> Option<(Tokens, bool)> {
    let ty = inner_type(ty, "Option").unwrap_or(ty);
    let inner = inner_type(ty, "Vec");
    let Type::Path(path) = inner.unwrap_or(ty) else {
        return None;
    };
    let last = path.path.segments.last()?;
    let kind = match last.ident.to_string().as_str() {
        "String" | "PathBuf" => quote!(#gdac::ValueKind::String),
        "bool" => quote!(#gdac::ValueKind::Bool),
        "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128"
        | "usize" => quote!(#gdac::ValueKind::Integer(|value| {
            <#path as ::core::convert::TryFrom<i64>>::try_from(value).is_ok()
        })),
        "f32" | "f64" => quote!(#gdac::ValueKind::Float),
        _ => return None,
    };
    Some((kind, inner.is_some()))
}

fn inner_type<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        GenericArgument::Type(inner) if last.ident == name => Some(inner),
        _ => None,
    }
}

fn docs(attrs: &[Attribute]) -> String {
    attrs
        .iter()
        .filter_map(|attr| string_value(&attr.meta, "doc"))
        .map(|line| line.trim().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}
