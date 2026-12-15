//! `#[derive(CallbackData)]` for `surfgram-callback-codec`.
//!
//! The derive turns a struct or enum into a typed callback payload:
//!
//! ```ignore
//! #[derive(surfgram_callback_codec::CallbackData)]
//! #[callback(prefix = "product", version = 1)]
//! enum ProductCallback {
//!     Open { id: u64 },
//!     Page { page: u32 },
//! }
//! ```
//!
//! With the `callback-codec` feature enabled on the facade, the same derive is
//! available as `surfgram::CallbackData`.
//!
//! Fields are encoded positionally in declaration order. Supported types are
//! integers, `bool`, `char`, `String`, `Option<T>` and nested types that also
//! derive `CallbackData`. Variant order is part of the wire format: bump the
//! format `version` when reordering or removing variants.

use crate::crate_path;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, GenericArgument, Ident, LitInt, LitStr, PathArguments, Type};

pub(crate) fn expand(input: TokenStream2) -> syn::Result<TokenStream2> {
    let item: DeriveInput = syn::parse2(input)?;
    if !item.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "`CallbackData` does not support generic types",
        ));
    }

    let codec = crate_path::plugin("surfgram-callback-codec", "callback_codec");
    let attrs = CallbackAttrs::parse(&item)?;
    let prefix = &attrs.prefix;
    let version = attrs.version;
    let name = &item.ident;
    let name_string = name.to_string();

    let (to_body, from_body) = match &item.data {
        Data::Struct(data) => {
            let to_body = struct_to_body(&data.fields, &codec)?;
            let from_body = struct_from_body(&data.fields, &codec)?;
            (to_body, from_body)
        }
        Data::Enum(data) => {
            let mut to_arms = Vec::new();
            let mut from_arms = Vec::new();
            for (index, variant) in data.variants.iter().enumerate() {
                let variant_name = &variant.ident;
                let index = index as u64;
                let (pattern, encodes) = variant_pattern(&variant.fields, variant_name)?;
                to_arms.push(quote! {
                    Self::#pattern => {
                        __surfgram_encoder.variant(#index);
                        #(#encodes;)*
                    }
                });

                let (bindings, constructs) = variant_decode(&variant.fields, variant_name)?;
                from_arms.push(quote! {
                    #index => {
                        #(#bindings)*
                        Self::#constructs
                    }
                });
            }

            let to_body = quote! {
                let mut __surfgram_encoder =
                    #codec::Encoder::new();
                match self {
                    #(#to_arms),*
                }
                __surfgram_encoder.finish()
            };
            let from_body = quote! {
                let mut __surfgram_decoder =
                    #codec::Decoder::new(__surfgram_body);
                let __surfgram_variant = __surfgram_decoder.u64()?;
                let __surfgram_value = match __surfgram_variant {
                    #(#from_arms),*,
                    _ => {
                        return ::core::result::Result::Err(
                            #codec::CallbackError::unknown_variant(
                                __surfgram_variant,
                                #name_string,
                            ),
                        );
                    }
                };
                if !__surfgram_decoder.is_empty() {
                    return ::core::result::Result::Err(
                        #codec::CallbackError::trailing(
                            __surfgram_decoder.remaining(),
                        ),
                    );
                }
                ::core::result::Result::Ok(__surfgram_value)
            };
            (to_body, from_body)
        }
        Data::Union(data) => {
            return Err(syn::Error::new_spanned(
                data.union_token,
                "`CallbackData` cannot be derived for unions",
            ));
        }
    };

    Ok(quote! {
        impl #codec::CallbackData for #name {
            const PREFIX: &'static str = #prefix;
            const VERSION: u8 = #version;

            fn to_body(&self) -> ::std::string::String {
                #to_body
            }

            fn from_body(
                __surfgram_body: &str,
            ) -> ::core::result::Result<Self, #codec::CallbackError> {
                #from_body
            }
        }
    })
}

struct CallbackAttrs {
    prefix: String,
    version: u8,
}

impl CallbackAttrs {
    fn parse(item: &DeriveInput) -> syn::Result<Self> {
        let mut prefix = None;
        let mut version = None;
        for attr in &item.attrs {
            if !attr.path().is_ident("callback") {
                continue;
            }
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("prefix") {
                    let value: LitStr = meta.value()?.parse()?;
                    prefix = Some(value.value());
                } else if meta.path.is_ident("version") {
                    let value: LitInt = meta.value()?.parse()?;
                    version = Some(value.base10_parse::<u8>()?);
                } else {
                    return Err(
                        meta.error("unsupported `callback` option; expected `prefix` or `version`")
                    );
                }
                Ok(())
            })?;
        }

        let prefix = prefix.unwrap_or_else(|| to_snake_case(&item.ident.to_string()));
        if prefix.is_empty() {
            return Err(syn::Error::new_spanned(
                &item.ident,
                "callback prefix must not be empty",
            ));
        }
        if !prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(syn::Error::new_spanned(
                &item.ident,
                "callback prefix must contain only ASCII letters, digits, `_` or `-`",
            ));
        }

        Ok(Self {
            prefix,
            version: version.unwrap_or(1),
        })
    }
}

/// The supported field types and how they are encoded.
enum Kind {
    UInt(Type),
    Int(Type),
    U128,
    I128,
    Bool,
    Char,
    String,
    Option(Box<Kind>),
    Nested(Type),
}

fn classify(ty: &Type) -> syn::Result<Kind> {
    let Type::Path(path) = ty else {
        return Err(syn::Error::new_spanned(
            ty,
            "unsupported callback field type; use an integer, bool, char, String, Option<T> or a type deriving CallbackData",
        ));
    };
    let segment = path
        .path
        .segments
        .last()
        .ok_or_else(|| syn::Error::new_spanned(ty, "unsupported callback field type"))?;
    let ident = segment.ident.to_string();

    if ident == "Option" {
        let PathArguments::AngleBracketed(args) = &segment.arguments else {
            return Err(syn::Error::new_spanned(
                ty,
                "`Option` in a callback field needs a type argument",
            ));
        };
        let inner = args.args.iter().find_map(|arg| match arg {
            GenericArgument::Type(ty) => Some(ty),
            _ => None,
        });
        let inner = inner.ok_or_else(|| {
            syn::Error::new_spanned(ty, "`Option` in a callback field needs a type argument")
        })?;
        return Ok(Kind::Option(Box::new(classify(inner)?)));
    }

    Ok(match ident.as_str() {
        "u8" | "u16" | "u32" | "u64" | "usize" => Kind::UInt(ty.clone()),
        "i8" | "i16" | "i32" | "i64" | "isize" => Kind::Int(ty.clone()),
        "u128" => Kind::U128,
        "i128" => Kind::I128,
        "bool" => Kind::Bool,
        "char" => Kind::Char,
        "String" => Kind::String,
        _ => Kind::Nested(ty.clone()),
    })
}

/// Encodes `value` (a reference expression) through `__surfgram_encoder`.
fn encode_expr(kind: &Kind, value: TokenStream2) -> TokenStream2 {
    match kind {
        Kind::UInt(_) => quote! { __surfgram_encoder.u64((*#value) as u64) },
        Kind::Int(_) => quote! { __surfgram_encoder.i64((*#value) as i64) },
        Kind::U128 => quote! { __surfgram_encoder.u128(*#value) },
        Kind::I128 => quote! { __surfgram_encoder.i128(*#value) },
        Kind::Bool => quote! { __surfgram_encoder.bool(*#value) },
        Kind::Char => quote! { __surfgram_encoder.char(*#value) },
        Kind::String => quote! { __surfgram_encoder.string(#value) },
        Kind::Option(inner) => {
            let inner_expr = encode_expr(inner, quote! { __surfgram_option_value });
            quote! {
                __surfgram_encoder.option(#value, |__surfgram_encoder, __surfgram_option_value| {
                    #inner_expr
                })
            }
        }
        Kind::Nested(ty) => quote! { __surfgram_encoder.nested::<#ty>(#value) },
    }
}

/// Decodes a value through `__surfgram_decoder`.
fn decode_expr(kind: &Kind) -> TokenStream2 {
    match kind {
        Kind::UInt(ty) => quote! { __surfgram_decoder.uint::<#ty>()? },
        Kind::Int(ty) => quote! { __surfgram_decoder.int::<#ty>()? },
        Kind::U128 => quote! { __surfgram_decoder.u128()? },
        Kind::I128 => quote! { __surfgram_decoder.i128()? },
        Kind::Bool => quote! { __surfgram_decoder.bool()? },
        Kind::Char => quote! { __surfgram_decoder.char()? },
        Kind::String => quote! { __surfgram_decoder.string()? },
        Kind::Option(inner) => {
            let inner_expr = decode_expr(inner);
            quote! {
                __surfgram_decoder.option(|__surfgram_decoder| {
                    let __surfgram_option_value = #inner_expr;
                    ::core::result::Result::Ok(__surfgram_option_value)
                })?
            }
        }
        Kind::Nested(ty) => quote! { __surfgram_decoder.nested::<#ty>()? },
    }
}

fn struct_to_body(fields: &Fields, codec: &TokenStream2) -> syn::Result<TokenStream2> {
    let mut encodes = Vec::new();
    for (index, field) in fields.iter().enumerate() {
        let kind = classify(&field.ty)?;
        let value = match &field.ident {
            Some(name) => quote! { &self.#name },
            None => {
                let index = syn::Index::from(index);
                quote! { &self.#index }
            }
        };
        encodes.push(encode_expr(&kind, value));
    }
    Ok(quote! {
        let mut __surfgram_encoder = #codec::Encoder::new();
        #(#encodes;)*
        __surfgram_encoder.finish()
    })
}

fn struct_from_body(fields: &Fields, codec: &TokenStream2) -> syn::Result<TokenStream2> {
    let mut bindings = Vec::new();
    let mut constructs = Vec::new();

    for (index, field) in fields.iter().enumerate() {
        let kind = classify(&field.ty)?;
        let decode = decode_expr(&kind);
        match &field.ident {
            Some(name) => {
                bindings.push(quote! { let #name = #decode; });
                constructs.push(quote! { #name });
            }
            None => {
                let binding = format_ident!("__surfgram_field_{}", index);
                bindings.push(quote! { let #binding = #decode; });
                constructs.push(quote! { #binding });
            }
        }
    }

    let construct = match fields {
        Fields::Named(_) => quote! { Self { #(#constructs),* } },
        Fields::Unnamed(_) => quote! { Self(#(#constructs),*) },
        Fields::Unit => quote! { Self },
    };

    // A type without fields has an empty body, but trailing bytes are invalid.
    if fields.iter().next().is_none() {
        return Ok(quote! {
            if !__surfgram_body.is_empty() {
                return ::core::result::Result::Err(
                    #codec::CallbackError::trailing(__surfgram_body),
                );
            }
            ::core::result::Result::Ok(#construct)
        });
    }

    Ok(quote! {
        let mut __surfgram_decoder = #codec::Decoder::new(__surfgram_body);
        #(#bindings)*
        if !__surfgram_decoder.is_empty() {
            return ::core::result::Result::Err(
                #codec::CallbackError::trailing(
                    __surfgram_decoder.remaining(),
                ),
            );
        }
        ::core::result::Result::Ok(#construct)
    })
}

fn variant_pattern(
    fields: &Fields,
    variant: &Ident,
) -> syn::Result<(TokenStream2, Vec<TokenStream2>)> {
    match fields {
        Fields::Unit => Ok((quote! { #variant }, Vec::new())),
        Fields::Named(named) => {
            let names: Vec<_> = named
                .named
                .iter()
                .map(|field| field.ident.clone().unwrap())
                .collect();
            let mut encodes = Vec::new();
            for field in &named.named {
                let name = field.ident.clone().unwrap();
                let kind = classify(&field.ty)?;
                encodes.push(encode_expr(&kind, quote! { #name }));
            }
            Ok((quote! { #variant { #(#names),* } }, encodes))
        }
        Fields::Unnamed(unnamed) => {
            let names: Vec<_> = (0..unnamed.unnamed.len())
                .map(|index| format_ident!("__surfgram_field_{}", index))
                .collect();
            let mut encodes = Vec::new();
            for (field, name) in unnamed.unnamed.iter().zip(&names) {
                let kind = classify(&field.ty)?;
                encodes.push(encode_expr(&kind, quote! { #name }));
            }
            Ok((quote! { #variant(#(#names),*) }, encodes))
        }
    }
}

fn variant_decode(
    fields: &Fields,
    variant: &Ident,
) -> syn::Result<(Vec<TokenStream2>, TokenStream2)> {
    let mut bindings = Vec::new();
    let mut values = Vec::new();

    for (index, field) in fields.iter().enumerate() {
        let kind = classify(&field.ty)?;
        let decode = decode_expr(&kind);
        let binding = format_ident!("__surfgram_field_{}", index);
        bindings.push(quote! { let #binding = #decode; });
        values.push(quote! { #binding });
    }

    let construct = match fields {
        Fields::Unit => quote! { #variant },
        Fields::Named(named) => {
            let names: Vec<_> = named
                .named
                .iter()
                .map(|field| field.ident.clone().unwrap())
                .collect();
            quote! { #variant { #(#names: #values),* } }
        }
        Fields::Unnamed(_) => quote! { #variant(#(#values),*) },
    };

    Ok((bindings, construct))
}

fn to_snake_case(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}
