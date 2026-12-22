//! Attribute macro for `vs-config`. Use it as `#[vs_config::config]`.

mod field;
mod options;
mod serde_attrs;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{quote, ToTokens};
use syn::punctuated::Punctuated;
use syn::{
    parse_macro_input, Data, DataStruct, DeriveInput, Error, Fields, Meta, Path, Result, Token,
};

use field::ConfigField;
use options::StructOptions;
use serde_attrs::SerdeAttrs;

/// Define settings that load from flags, environment variables, and files.
///
/// Adds Serde's `Deserialize` and implements `vs_config::Config`. Options:
///
/// - `env_prefix = "APP_"` replaces the prefix derived from the binary name.
/// - `defaults` uses the struct's `Default` value beneath every other source.
/// - `validate = path` checks the merged settings with `fn(&Self) -> Result<(), E>`.
/// - `command = |command| ...` customizes the Clap command.
///
/// Fields accept `#[vs_config::field(...)]` with these options:
///
/// - `short` or `short = 'x'` adds a short flag.
/// - `long = "name"` and `env = "NAME"` set exact names. `false` removes them.
/// - `default = value` sets a fallback. `default` alone uses the type's `Default`.
/// - `nested` groups another config struct. `prefix = "name"` renames its flags
///   and variables, and `prefix = ""` removes the group's segment.
/// - `file_only` leaves the field to config files.
/// - `arg = |arg| ...` customizes the Clap argument.
#[proc_macro_attribute]
pub fn config(args: TokenStream, input: TokenStream) -> TokenStream {
    let options = parse_macro_input!(args as StructOptions);
    let item = parse_macro_input!(input as DeriveInput);
    expand(options, item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(options: StructOptions, mut item: DeriveInput) -> Result<Tokens> {
    let ident = item.ident.clone();
    if !item.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &item.generics,
            "vs_config::config does not support generic structs",
        ));
    }
    let Data::Struct(DataStruct {
        fields: Fields::Named(fields),
        ..
    }) = &mut item.data
    else {
        return Err(Error::new_spanned(
            ident,
            "vs_config::config requires a struct with named fields",
        ));
    };

    let serde = SerdeAttrs::parse(&item.attrs)?;
    let fields = fields
        .named
        .iter_mut()
        .map(|field| ConfigField::take(field, &ident, &serde, options.defaults))
        .collect::<Result<Vec<_>>>()?;
    let schemas = fields.iter().filter_map(|field| field.schema.as_ref());
    let checks = fields.iter().filter_map(|field| field.validate.as_ref());
    let default_fns = fields.iter().filter_map(|field| field.default_fn.as_ref());

    let docs = docs(&item.attrs);
    let env_prefix = option(options.env_prefix.as_ref());
    let command = option(options.command.as_ref());
    let defaults = option(options.defaults.then(|| {
        quote!(|| ::vs_config::__private::to_node(&<Self as ::core::default::Default>::default()))
    }));
    let validate = options
        .validate
        .map(|check| quote!(::vs_config::__private::validate(self, #check)?;));

    let derived = derives(&item.attrs)?;
    let has = |name: &str| {
        derived
            .iter()
            .any(|path| path.segments.last().is_some_and(|last| last.ident == name))
    };
    let deserialize =
        (!has("Deserialize")).then(|| quote!(#[derive(::vs_config::serde::Deserialize)]));
    let serialize = (options.defaults && !has("Serialize"))
        .then(|| quote!(#[derive(::vs_config::serde::Serialize)]));
    let serde_crate = (!serde.has_crate).then(|| quote!(#[serde(crate = "::vs_config::serde")]));
    // Covers fields that serialization skips, and plain Serde use.
    let serde_default = (options.defaults && !serde.has_default).then(|| quote!(#[serde(default)]));

    Ok(quote! {
        #deserialize
        #serialize
        #serde_crate
        #serde_default
        #item

        impl #ident {
            #(#default_fns)*
        }

        impl ::vs_config::Config for #ident {
            fn __schema() -> ::vs_config::__private::Schema {
                ::vs_config::__private::Schema {
                    program: ::core::option_env!("CARGO_BIN_NAME")
                        .unwrap_or(::core::env!("CARGO_PKG_NAME")),
                    docs: #docs,
                    env_prefix: #env_prefix,
                    defaults: #defaults,
                    command: #command,
                    fields: ::std::vec![#(#schemas),*],
                }
            }

            fn __validate(&self) -> ::core::result::Result<(), ::vs_config::__private::Invalid> {
                #(#checks)*
                #validate
                ::core::result::Result::Ok(())
            }
        }
    })
}

fn derives(attrs: &[syn::Attribute]) -> Result<Vec<Path>> {
    let mut paths = Vec::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("derive")) {
        paths.extend(attr.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)?);
    }
    Ok(paths)
}

/// Join doc comment lines without the space that follows `///`.
fn docs(attrs: &[syn::Attribute]) -> String {
    let lines: Vec<String> = attrs
        .iter()
        .filter_map(|attr| match &attr.meta {
            Meta::NameValue(meta) if meta.path.is_ident("doc") => match &meta.value {
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(text),
                    ..
                }) => Some(text.value().trim().to_owned()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    lines.join("\n")
}

fn option(value: Option<impl ToTokens>) -> Tokens {
    match value {
        Some(value) => quote!(::core::option::Option::Some(#value)),
        None => quote!(::core::option::Option::None),
    }
}
