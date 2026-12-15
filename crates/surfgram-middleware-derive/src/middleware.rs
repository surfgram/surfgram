//! Expansion of `#[surfgram_middleware::middleware]` (or
//! `#[surfgram::middleware::middleware]` when the plugin is enabled as a
//! feature).
//!
//! A middleware is an `async fn` that runs before the handlers of an update.
//! Returning `Some(value)` makes `value` available to handlers of that update
//! (as an argument of that type); returning `None` blocks the update.
//!
//! The generated unit struct implements the plugin's `Middleware` trait and is
//! registered in `inventory`, so the plugin crate collects every middleware of
//! the binary without an explicit registration call.

use crate::crate_path;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{FnArg, GenericArgument, ItemFn, PathArguments, ReturnType, Type};

pub(crate) fn expand(attr: TokenStream2, item: TokenStream2) -> syn::Result<TokenStream2> {
    let mut function: ItemFn = syn::parse2(item)?;
    let order = parse_order(attr)?;
    let middleware = crate_path::plugin("surfgram-middleware", "middleware");
    let krate = crate_path::runtime();

    if function.sig.asyncness.is_none() {
        return Err(syn::Error::new_spanned(
            &function.sig,
            "middleware must be `async fn`",
        ));
    }

    let ret_ty = match &function.sig.output {
        ReturnType::Type(_, ty) => &**ty,
        ReturnType::Default => {
            return Err(syn::Error::new_spanned(
                &function.sig,
                "middleware must return `Option<T>`",
            ))
        }
    };

    if option_inner(ret_ty).is_none() {
        return Err(syn::Error::new_spanned(
            ret_ty,
            "middleware must return `Option<T>`",
        ));
    }

    let mut extracts = Vec::new();
    let mut call_args = Vec::new();
    let mut payload_taken = false;
    let mut state_index = 0usize;

    for arg in function.sig.inputs.iter() {
        let FnArg::Typed(pat) = arg else {
            return Err(syn::Error::new_spanned(
                arg,
                "middleware cannot take `self`; use a free function",
            ));
        };

        let Type::Path(path) = &*pat.ty else {
            return Err(syn::Error::new_spanned(
                &pat.ty,
                "unsupported middleware argument type",
            ));
        };

        let Some(segment) = path.path.segments.last() else {
            return Err(syn::Error::new_spanned(
                &pat.ty,
                "unsupported middleware argument type",
            ));
        };

        let name = segment.ident.to_string();

        if name == "Bot" {
            let var = format_ident!("__surfgram_bot");
            extracts.push(quote! { let #var = ::core::clone::Clone::clone(bot); });
            call_args.push(quote! { #var });
        } else if is_path_type(&name, segment) {
            return Err(syn::Error::new_spanned(
                &pat.ty,
                "middlewares cannot take `Path<T>`",
            ));
        } else if let Some(trigger) = surfgram_macro_kit::trigger_for_payload(&name) {
            if payload_taken {
                return Err(syn::Error::new_spanned(
                    &pat.ty,
                    "payload already taken by an earlier argument",
                ));
            }
            payload_taken = true;

            let payload = trigger
                .payloads
                .iter()
                .find(|payload| payload.ty == name)
                .expect("trigger_for_payload returned a trigger without this payload");

            let field = format_ident!("{}", trigger.field);
            let unbox_field = trigger.boxed.then(|| quote! { let payload = &**payload; });

            let select_variant = match (payload.variant, trigger.payload_enum) {
                (Some(variant), Some(enum_ty)) => {
                    let enum_ident = format_ident!("{}", enum_ty);
                    let variant = format_ident!("{}", variant);
                    let unbox = payload
                        .variant_boxed
                        .then(|| quote! { let payload = &**payload; });
                    Some(quote! {
                        let payload = match payload {
                            #krate::#enum_ident::#variant(inner) => inner,
                            _ => return #middleware::MiddlewareResult::Continue,
                        };
                        #unbox
                    })
                }
                _ => None,
            };

            extracts.push(quote! {
                let Some(payload) = update.#field.as_ref() else {
                    return #middleware::MiddlewareResult::Continue;
                };
                #unbox_field
                #select_variant
                let payload = ::core::clone::Clone::clone(payload);
            });
            call_args.push(quote! { payload });
        } else {
            let var = format_ident!("__surfgram_state_{}", state_index);
            state_index += 1;
            let ty = &pat.ty;
            extracts.push(quote! {
                let #var: #ty = match <#ty as #krate::FromState>::from_state(ctx) {
                    ::core::option::Option::Some(value) => value,
                    ::core::option::Option::None => {
                        #krate::__private::tracing::error!(
                            middleware = ::core::stringify!(#name),
                            state = ::core::stringify!(#ty),
                            "middleware requires state (use `Bot::state(...)`)"
                        );
                        return #middleware::MiddlewareResult::Block;
                    }
                };
            });
            call_args.push(quote! { #var });
        }
    }

    if call_args.is_empty() {
        return Err(syn::Error::new(
            function.sig.ident.span(),
            "middleware has no payload, `Bot`, or state argument",
        ));
    }

    let name = function.sig.ident.clone();
    let impl_name = format_ident!("__surfgram_mw_{}", name);
    let make_name = format_ident!("__surfgram_make_mw_{}", name);

    function.sig.ident = impl_name.clone();

    Ok(quote! {
        #function

        #[allow(non_camel_case_types)]
        #[doc(hidden)]
        pub struct #name;

        impl #middleware::Middleware for #name {
            fn process<'a>(
                &'a self,
                update: &'a #krate::Update,
                bot: &'a #krate::Bot,
                ctx: &'a #krate::Context,
            ) -> #middleware::MiddlewareFuture<'a> {
                ::std::boxed::Box::pin(async move {
                    #(#extracts)*
                    match #impl_name(#(#call_args),*).await {
                        ::core::option::Option::Some(value) => {
                            #middleware::MiddlewareResult::Inject(
                                ::std::boxed::Box::new(value),
                            )
                        }
                        ::core::option::Option::None => {
                            #middleware::MiddlewareResult::Block
                        }
                    }
                })
            }
        }

        #[doc(hidden)]
        fn #make_name() -> ::std::sync::Arc<dyn #middleware::Middleware> {
            ::std::sync::Arc::new(#name)
        }

        #krate::__private::inventory::submit! {
            #middleware::MiddlewareRegistration {
                name: ::core::stringify!(#name),
                order: #order,
                create: #make_name,
            }
        }
    })
}

fn parse_order(attr: TokenStream2) -> syn::Result<i32> {
    if attr.is_empty() {
        return Ok(0);
    }

    let metas = syn::parse::Parser::parse2(
        syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
        attr,
    )?;

    let mut order = 0;
    for meta in metas {
        match meta {
            syn::Meta::NameValue(value) if value.path.is_ident("order") => {
                let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Int(value),
                    ..
                }) = value.value
                else {
                    return Err(syn::Error::new_spanned(value, "`order` must be an integer"));
                };
                order = value.base10_parse()?;
            }
            other => {
                return Err(syn::Error::new_spanned(
                    other,
                    "expected `order = <integer>`",
                ))
            }
        }
    }
    Ok(order)
}

fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    match args.args.first() {
        Some(GenericArgument::Type(ty)) => Some(ty),
        _ => None,
    }
}

fn is_path_type(name: &str, segment: &syn::PathSegment) -> bool {
    if name == "Path" {
        return true;
    }
    if name != "Option" && name != "Result" {
        return false;
    }
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return false;
    };
    args.args.iter().any(|arg| match arg {
        GenericArgument::Type(Type::Path(path)) => path
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "Path"),
        _ => false,
    })
}
