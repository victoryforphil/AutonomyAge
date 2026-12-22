use heck::ToShoutySnakeCase;
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use proc_macro_crate::{crate_name, FoundCrate};
use quote::{format_ident, quote};
use syn::{
    ext::IdentExt, parse::Parser, parse_macro_input, parse_quote, Data, DeriveInput, Error, Fields,
    LitStr, Result, Visibility,
};

/// Add Serde deserialization and `conf`-based settings to a named struct.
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
    syn::meta::parser(|meta| {
        if meta.path.is_ident("env_prefix") {
            prefix = meta.value()?.parse::<LitStr>()?.value();
            Ok(())
        } else {
            Err(meta.error("expected env_prefix = \"APP_\""))
        }
    })
    .parse(args)?;

    for field in &mut fields.named {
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
    }

    let gdac = match crate_name("gdac").map_err(|error| Error::new(Span::call_site(), error))? {
        FoundCrate::Itself => quote!(::gdac),
        FoundCrate::Name(name) => {
            let name = format_ident!("{name}");
            quote!(::#name)
        }
    };
    let serde_path = format!("{}::serde", gdac.to_string().replace(' ', ""));
    let config_env = format!("{prefix}CONFIG");
    let name = ident.unraw().to_string();
    let runner = format_ident!("__Gdac{name}Args");
    let docs = item.attrs.iter().filter(|attr| attr.path().is_ident("doc"));
    Ok(quote! {
        #[derive(::conf::Conf, #gdac::serde::Deserialize)]
        #[conf(serde, env_prefix = #prefix)]
        #[serde(crate = #serde_path)]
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

                fn from_args(args: Self::Args) -> Self {
                    args.settings
                }
            }
        };
    })
}
