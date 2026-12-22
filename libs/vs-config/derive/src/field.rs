use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{
    parse_quote, Error, Expr, ExprLit, ExprUnary, Field, GenericArgument, Ident, Lit, LitStr,
    PathArguments, Result, Type, UnOp,
};

use crate::options::{Fallback, FieldOptions, Name, Short};
use crate::serde_attrs::SerdeAttrs;
use crate::{docs, option};

/// Collections whose flag can be repeated.
const LISTS: &[&str] = &["Vec", "VecDeque", "HashSet", "BTreeSet"];

/// Generated code for one field. Skipped fields produce nothing.
#[derive(Default)]
pub struct ConfigField {
    pub schema: Option<Tokens>,
    pub validate: Option<Tokens>,
    pub default_fn: Option<Tokens>,
}

impl ConfigField {
    /// Consume the field's options and add the Serde attributes they imply.
    pub fn take(
        field: &mut Field,
        owner: &Ident,
        container: &SerdeAttrs,
        struct_defaults: bool,
    ) -> Result<Self> {
        let options = FieldOptions::take(&mut field.attrs)?;
        let serde = SerdeAttrs::parse(&field.attrs)?;
        let span = field.span();
        options.check(span)?;
        if serde.skip {
            return Ok(Self::default());
        }
        if serde.flatten && !options.file_only {
            return Err(Error::new(
                span,
                "use `nested, prefix = \"\"` for a settings group, or add `file_only`",
            ));
        }
        if options.default.is_some() && (struct_defaults || serde.has_default) {
            return Err(Error::new(span, "this field already has a default"));
        }

        let ident = field.ident.clone().expect("fields are named");
        let name = ident.unraw().to_string();
        let key = serde.rename.clone().unwrap_or_else(|| container.key(&name));
        let aliases = &serde.aliases;
        let docs = docs(&field.attrs);
        let (inner, optional) = match generic_argument(&field.ty, "Option") {
            Some(inner) => (inner.clone(), true),
            None => (field.ty.clone(), false),
        };

        let mut output = Self::default();
        let mut text = None;
        let kind = if options.nested {
            let optional = optional || serde.has_default;
            let prefix = option(options.prefix.as_ref());
            output.validate = Some(match generic_argument(&field.ty, "Option") {
                Some(_) => quote! {
                    if let ::core::option::Option::Some(nested) = &self.#ident {
                        ::vs_config::Config::__validate(nested)
                            .map_err(|error| error.within(#key))?;
                    }
                },
                None => quote! {
                    ::vs_config::Config::__validate(&self.#ident)
                        .map_err(|error| error.within(#key))?;
                },
            });
            quote!(Nested(::vs_config::__private::Nested {
                schema: <#inner as ::vs_config::Config>::__schema,
                prefix: #prefix,
                optional: #optional,
            }))
        } else {
            let switch = is_named(&inner, &["bool"]);
            let list = is_named(&inner, LISTS);
            let mut shown = None;
            match &options.default {
                Some(Fallback::Value(value)) => {
                    text = string_literal(value).cloned();
                    if text.is_some() && serde.custom {
                        return Err(Error::new_spanned(
                            value,
                            "a field with a custom deserializer needs a typed default expression",
                        ));
                    }
                    shown = shown_default(value);
                    let (path, function) = default_fn(owner, &name, &field.ty, value);
                    field.attrs.push(parse_quote!(#[serde(default = #path)]));
                    output.default_fn = Some(function);
                }
                Some(Fallback::Type) => field.attrs.push(parse_quote!(#[serde(default)])),
                // An absent switch is off and an absent list is empty, as in Clap.
                None if !optional
                    && (switch || list)
                    && !(struct_defaults || serde.has_default || container.has_default) =>
                {
                    field.attrs.push(parse_quote!(#[serde(default)]));
                }
                None => {}
            }

            if options.file_only {
                quote!(FileOnly)
            } else {
                let short = option(options.short.map(|short| match short {
                    Short::Exact(letter) => quote!(#letter),
                    Short::FirstLetter => {
                        let letter = name.chars().next();
                        quote!(#letter)
                    }
                }));
                let long = name_tokens(options.long);
                let env = name_tokens(options.env);
                let default_help = option(shown);
                let arg = option(options.arg);
                quote!(Setting(::vs_config::__private::Setting {
                    docs: #docs,
                    short: #short,
                    long: #long,
                    env: #env,
                    switch: #switch,
                    list: #list,
                    default_help: #default_help,
                    arg: #arg,
                }))
            }
        };
        let default = option(text);
        output.schema = Some(quote!(::vs_config::__private::Field {
            name: #name,
            key: #key,
            aliases: &[#(#aliases),*],
            default: #default,
            kind: ::vs_config::__private::Kind::#kind,
        }));
        Ok(output)
    }
}

/// Serde takes defaults as function paths, so each value gets a hidden function.
fn default_fn(owner: &Ident, name: &str, ty: &Type, value: &Expr) -> (LitStr, Tokens) {
    let function = format_ident!("__vs_config_default_{name}");
    let path = LitStr::new(&format!("{owner}::{function}"), value.span());
    let body = match string_literal(value) {
        Some(text) => quote!(::vs_config::__private::from_default_text(#text)),
        None => quote!(#value),
    };
    let tokens = quote! {
        #[doc(hidden)]
        fn #function() -> #ty {
            #body
        }
    };
    (path, tokens)
}

fn name_tokens(name: Option<Name>) -> Tokens {
    match name {
        None => quote!(::vs_config::__private::Name::Auto),
        Some(Name::Exact(name)) => quote!(::vs_config::__private::Name::Exact(#name)),
        Some(Name::Off) => quote!(::vs_config::__private::Name::Off),
    }
}

fn string_literal(value: &Expr) -> Option<&LitStr> {
    match value {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text),
            ..
        }) => Some(text),
        _ => None,
    }
}

/// Help shows literals. Printing the source of other expressions could mislead.
fn shown_default(value: &Expr) -> Option<String> {
    match value {
        Expr::Lit(ExprLit { lit, .. }) => match lit {
            Lit::Str(text) => Some(text.value()),
            Lit::Int(number) => Some(number.base10_digits().to_owned()),
            Lit::Float(number) => Some(number.base10_digits().to_owned()),
            Lit::Bool(value) => Some(value.value.to_string()),
            Lit::Char(value) => Some(value.value().to_string()),
            _ => None,
        },
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr,
            ..
        }) => shown_default(expr).map(|number| format!("-{number}")),
        _ => None,
    }
}

fn is_named(ty: &Type, names: &[&str]) -> bool {
    match ty {
        Type::Path(ty) => ty
            .path
            .segments
            .last()
            .is_some_and(|last| names.iter().any(|name| last.ident == name)),
        _ => false,
    }
}

fn generic_argument<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    let Type::Path(path) = ty else { return None };
    if !is_named(ty, &[name]) {
        return None;
    }
    match &path.path.segments.last()?.arguments {
        PathArguments::AngleBracketed(arguments) => {
            arguments.args.iter().find_map(|argument| match argument {
                GenericArgument::Type(ty) => Some(ty),
                _ => None,
            })
        }
        _ => None,
    }
}
