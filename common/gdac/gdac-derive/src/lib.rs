use heck::ToShoutySnakeCase;
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use proc_macro_crate::{crate_name, FoundCrate};
use quote::{format_ident, quote};
use syn::{
    ext::IdentExt, parse::Parser, parse_macro_input, parse_quote, punctuated::Punctuated,
    Attribute, Data, DeriveInput, Error, Expr, ExprLit, Field, Fields, Ident, Lit, LitStr, Meta,
    Result, Token, Visibility,
};

/// Add Serde deserialization and `conf`-based settings to a named struct.
/// Use `defaults` to merge the struct's `Default` values beneath files, env,
/// and CLI flags. `#[gdac::field(conf(...), serde(...), lua(...))]` forwards
/// the listed options to the corresponding field attributes. A simple Serde
/// field rename also sets the `conf` file key unless `conf(serde(...))` is set.
/// Use `#[gdac::field(default = value)]` to set a field's `conf` fallback.
#[proc_macro_attribute]
pub fn config(args: TokenStream, input: TokenStream) -> TokenStream {
    let item = parse_macro_input!(input as DeriveInput);
    expand(args, item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(args: TokenStream, mut item: DeriveInput) -> Result<Tokens> {
    let ident = &item.ident;
    let Data::Struct(syn::DataStruct {
        fields: Fields::Named(fields),
        ..
    }) = &mut item.data
    else {
        return Err(Error::new_spanned(
            ident,
            "GDAC config requires named fields",
        ));
    };
    if !matches!(item.vis, Visibility::Public(_)) || !item.generics.params.is_empty() {
        return Err(Error::new_spanned(
            ident,
            "GDAC config requires a public, non-generic struct",
        ));
    }

    let mut prefix = format!("{}_", ident.unraw().to_string().to_shouty_snake_case());
    let mut defaults = false;
    syn::meta::parser(|meta| {
        if meta.path.is_ident("env_prefix") {
            prefix = meta.value()?.parse::<LitStr>()?.value();
            Ok(())
        } else if meta.path.is_ident("defaults") && !defaults {
            defaults = true;
            Ok(())
        } else {
            Err(meta.error("expected env_prefix = \"APP_\" or defaults"))
        }
    })
    .parse(args)?;

    let gdac_name =
        match crate_name("gdac").map_err(|error| Error::new(Span::call_site(), error))? {
            FoundCrate::Itself => format_ident!("gdac"),
            FoundCrate::Name(name) => format_ident!("{name}"),
        };
    let gdac = quote!(::#gdac_name);

    for field in &mut fields.named {
        prepare_field(field, &gdac_name)?;
    }

    let serde_path = format!("{}::serde", gdac.to_string().replace(' ', ""));
    let config_env = format!("{prefix}CONFIG");
    let name = ident.unraw().to_string();
    let runner = format_ident!("__Gdac{name}Args");
    let docs = item.attrs.iter().filter(|attr| attr.path().is_ident("doc"));
    let serialize = defaults.then(|| quote!(#[derive(#gdac::serde::Serialize)]));
    let serde_defaults = (defaults && !has_option(&item.attrs, "serde", "default")?)
        .then(|| quote!(#[serde(default)]));
    let default_layer = defaults.then(|| quote! {
        fn with_defaults<'a>(builder: #gdac::ConfigBuilder<'a, Self>) -> #gdac::ConfigBuilder<'a, Self> {
            builder.defaults()
        }
    });
    Ok(quote! {
        #[derive(::conf::Conf, #gdac::serde::Deserialize)]
        #[conf(serde, env_prefix = #prefix)]
        #[serde(crate = #serde_path)]
        #serialize
        #serde_defaults
        #item

        const _: () = {
            #(#docs)*
            #[derive(::conf::Conf)]
            #[conf(serde, display_name = #name)]
            pub struct #runner {
                /// Load configuration from a file.
                #[conf(long = "config", serde(skip), value_parser_os = |path: &::std::ffi::OsStr| {
                    Ok::<::std::path::PathBuf, ::std::convert::Infallible>(path.into())
                })]
                _config: Option<::std::path::PathBuf>,
                #[conf(flatten, serde(flatten))]
                settings: #ident,
            }

            impl #gdac::Config for #ident {
                const CONFIG_ENV: &'static str = #config_env;
                type Args = #runner;

                #default_layer

                fn from_args(args: Self::Args) -> Self {
                    args.settings
                }
            }
        };
    })
}

fn prepare_field(field: &mut Field, gdac: &Ident) -> Result<()> {
    const FIELD_OPTIONS: &str = "expected default = value, conf(...), serde(...), or lua(...)";
    let mut default = None;
    let mut file_name = None;
    for attr in std::mem::take(&mut field.attrs) {
        let path = &attr.path().segments;
        if path.len() != 2 || path[0].ident != *gdac || path[1].ident != "field" {
            field.attrs.push(attr);
            continue;
        }

        for option in attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)? {
            if let Meta::NameValue(value) = &option {
                if value.path.is_ident("default") {
                    if default.replace(value.value.clone()).is_some() {
                        return Err(Error::new_spanned(value, "duplicate field default"));
                    }
                    continue;
                }
            }
            let Meta::List(list) = &option else {
                return Err(Error::new_spanned(option, FIELD_OPTIONS));
            };
            if list.path.is_ident("serde") {
                let options =
                    list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
                file_name = options
                    .into_iter()
                    .find(|option| matches!(option, Meta::NameValue(rename) if rename.path.is_ident("rename")))
                    .or(file_name);
            } else if !(list.path.is_ident("conf") || list.path.is_ident("lua")) {
                return Err(Error::new_spanned(option, FIELD_OPTIONS));
            }
            field.attrs.push(parse_quote!(#[#option]));
        }
    }

    if !field.attrs.iter().any(|attr| attr.path().is_ident("conf")) {
        if field
            .ident
            .as_ref()
            .is_some_and(|name| name.unraw() == "config")
        {
            return Err(Error::new_spanned(
                field,
                "--config is reserved; choose a different flag with #[conf(long = \"...\")]",
            ));
        }
        field.attrs.push(parse_quote!(#[conf(long, env)]));
    }
    if let Some(default) = default {
        let attr = match default {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) => parse_quote!(#[conf(default_value = #text)]),
            value => parse_quote!(#[conf(default(#value))]),
        };
        field.attrs.push(attr);
    }
    if let Some(file_name) = file_name {
        if !has_option(&field.attrs, "conf", "serde")? {
            field.attrs.push(parse_quote!(#[conf(serde(#file_name))]));
        }
    }
    Ok(())
}

fn has_option(attrs: &[Attribute], namespace: &str, name: &str) -> Result<bool> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident(namespace)) {
        let options = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
        if options.iter().any(|option| option.path().is_ident(name)) {
            return Ok(true);
        }
    }
    Ok(false)
}
