//! Shared expansion logic for the generated `#[on_<update>]` attribute macros.

use crate::handler::{handler_args, handler_await, path_mode, ArgKind, PathMode};
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::{ExprPath, FnArg, GenericArgument, ItemFn, LitStr, PathArguments, Type};

pub(crate) fn runtime_crate_path() -> syn::Path {
    if let Ok(found) = proc_macro_crate::crate_name("surfgram") {
        return match found {
            proc_macro_crate::FoundCrate::Itself => syn::parse_quote!(::surfgram),
            proc_macro_crate::FoundCrate::Name(name) => {
                let ident = format_ident!("{}", name);
                syn::parse_quote!(::#ident)
            }
        };
    }
    if let Ok(found) = proc_macro_crate::crate_name("surfgram-core") {
        return match found {
            proc_macro_crate::FoundCrate::Itself => syn::parse_quote!(crate),
            proc_macro_crate::FoundCrate::Name(name) => {
                let ident = format_ident!("{}", name);
                syn::parse_quote!(::#ident)
            }
        };
    }
    syn::parse_quote!(::surfgram)
}

pub(crate) struct Filter<'a> {
    pub(crate) field: &'a str,
}

pub(crate) struct Payload<'a> {
    pub(crate) ty: &'a str,
    pub(crate) variant: Option<&'a str>,
    pub(crate) filter: Option<Filter<'a>>,
}

pub(crate) struct Trigger<'a> {
    pub(crate) field: &'a str,
    pub(crate) payload_enum: Option<&'a str>,
    pub(crate) payloads: &'a [Payload<'a>],
}

enum TriggerAttr {
    Pattern(LitStr),
    Predicate(ExprPath),
}

pub(crate) fn expand(trigger: &Trigger, attr: TokenStream2, item: TokenStream2) -> TokenStream2 {
    let function: ItemFn = match syn::parse2(item) {
        Ok(f) => f,
        Err(e) => return e.to_compile_error(),
    };
    match try_expand(trigger, attr, &function) {
        Ok(tokens) => tokens,
        Err(e) => e.to_compile_error(),
    }
}

fn parse_attr(attr: TokenStream2) -> syn::Result<Option<TriggerAttr>> {
    if attr.is_empty() {
        return Ok(None);
    }
    if let Ok(lit) = syn::parse2::<LitStr>(attr.clone()) {
        return Ok(Some(TriggerAttr::Pattern(lit)));
    }
    if let Ok(path) = syn::parse2::<ExprPath>(attr.clone()) {
        return Ok(Some(TriggerAttr::Predicate(path)));
    }
    Err(syn::Error::new(
        attr.span(),
        "expected a string literal pattern (e.g. `\"hello\"`) or a predicate function path (e.g. `filter_func`)",
    ))
}

fn compute_priority(attr: Option<&TriggerAttr>) -> u32 {
    match attr {
        None => 0,
        Some(TriggerAttr::Predicate(_)) => 500,
        Some(TriggerAttr::Pattern(lit)) => {
            let p = lit.value();
            if p.contains('{') {
                let mut lit_len = 0u32;
                let mut param_count = 0u32;
                let mut in_param = false;
                for c in p.chars() {
                    match c {
                        '{' => {
                            in_param = true;
                            param_count += 1;
                        }
                        '}' => in_param = false,
                        _ if !in_param => lit_len += 1,
                        _ => {}
                    }
                }
                1000 + lit_len * 10 + param_count
            } else if p.ends_with('*') {
                100 + (p.len() as u32 - 1)
            } else {
                10000 + p.len() as u32
            }
        }
    }
}

fn resolve_predicate_payload<'a>(
    trigger: &'a Trigger<'a>,
    payload_for_handler: Option<&'a Payload<'a>>,
    span: Span,
) -> syn::Result<&'a Payload<'a>> {
    if let Some(p) = payload_for_handler {
        return Ok(p);
    }
    if trigger.payloads.len() == 1 {
        return Ok(&trigger.payloads[0]);
    }
    let variants: Vec<&str> = trigger.payloads.iter().map(|p| p.ty).collect();
    Err(syn::Error::new(
        span,
        format!(
            "cannot infer predicate argument type for `{}`; add one of ({}) to handler arguments",
            trigger.field,
            variants.join(", "),
        ),
    ))
}

fn try_expand(
    trigger: &Trigger,
    attr: TokenStream2,
    function: &ItemFn,
) -> syn::Result<TokenStream2> {
    let krate = runtime_crate_path();
    if function.sig.asyncness.is_none() {
        return Err(syn::Error::new(
            function.sig.ident.span(),
            "a handler must be `async fn`",
        ));
    }

    let payload_types: Vec<&str> = trigger.payloads.iter().map(|p| p.ty).collect();

    // Generic extractors (e.g. `Flow<T>`) are resolved asynchronously via
    // `surfgram::FromContext` by macro-kit. Handlers that only use classic args
    // (payload/Bot/Path/FromState) stay on the built-in fast path.
    match handler_route(function, &payload_types) {
        HandlerRoute::Classic => {}
        HandlerRoute::Plugin => return expand_ctx(trigger, attr, function),
        HandlerRoute::Mixed(span) => {
            return Err(syn::Error::new(
                span,
                "handler mixes plugin extractors (like `Flow<T>`) with `Path<...>`/state args;                  use plugin extractors with payload/Bot args, or keep classic args together",
            ));
        }
    }

    let args = handler_args(function, &payload_types)?;

    let payload_for_handler = match args.payload.as_deref() {
        Some(ty) => Some(
            trigger
                .payloads
                .iter()
                .find(|p| p.ty == ty)
                .ok_or_else(|| {
                    let expected: Vec<&str> = trigger.payloads.iter().map(|p| p.ty).collect();
                    let span = find_payload_arg_span(function, ty)
                        .unwrap_or_else(|| function.sig.ident.span());
                    let accepts = if expected.len() == 1 {
                        format!("accepts only `{}`", expected[0])
                    } else {
                        format!("accept one of: {}", expected.join(", "))
                    };
                    syn::Error::new(
                        span,
                        format!(
                            "handler takes an unknown payload type; `{field}` handlers {accepts}",
                            field = trigger.field,
                        ),
                    )
                })?,
        ),
        None => None,
    };

    let filter = match &args.payload {
        Some(_) => payload_for_handler.and_then(|p| p.filter.as_ref()),
        None => trigger
            .payloads
            .iter()
            .find(|p| p.filter.is_some())
            .and_then(|p| p.filter.as_ref()),
    };

    let parsed_attr = parse_attr(attr)?;
    let pattern = match &parsed_attr {
        Some(TriggerAttr::Pattern(lit)) => Some(lit),
        _ => None,
    };

    let priority = compute_priority(parsed_attr.as_ref());

    let has_path = args.kinds.iter().any(|k| matches!(k, ArgKind::Path(_)));
    let has_template = pattern.is_some_and(|p| p.value().contains('{'));

    if has_path && !has_template {
        return Err(syn::Error::new(
            pattern.map_or(function.sig.ident.span(), |p| p.span()),
            "`Path<...>` requires placeholders in the pattern: \
             `#[on_message(\"/ban {user_id}\")]`",
        ));
    }

    let trigger_str: String = match (pattern, filter) {
        (Some(_), Some(filter)) => format!("{}.{}", trigger.field, filter.field),
        (Some(p), None) => {
            return Err(syn::Error::new(
                p.span(),
                format!(
                    "`#[on_{field}]` does not accept a string pattern: this update has no filterable field",
                    field = trigger.field,
                ),
            ));
        }
        (None, _) => trigger.field.to_string(),
    };

    let pattern_tokens = match pattern {
        Some(p) => quote! { ::core::option::Option::Some(#p) },
        None => quote! { ::core::option::Option::None },
    };

    let name = &function.sig.ident;
    let dispatch = format_ident!("__surfgram_dispatch_{}", name);
    let field = format_ident!("{}", trigger.field);
    let handler_name_str = name.to_string();

    let predicate_tokens = match &parsed_attr {
        Some(TriggerAttr::Predicate(pred_path)) => {
            let target_payload =
                resolve_predicate_payload(trigger, payload_for_handler, pred_path.span())?;

            let field_type_str = trigger.payload_enum.unwrap_or(target_payload.ty);
            let field_type = parse_type(field_type_str)?;

            let select_variant = match (target_payload.variant, trigger.payload_enum) {
                (Some(variant), Some(enum_ty)) => {
                    let enum_ident = format_ident!("{}", enum_ty);
                    let variant = format_ident!("{}", variant);
                    Some(quote! {
                        let payload = match payload {
                            #krate::#enum_ident::#variant(inner) => inner,
                            _ => return false,
                        };
                    })
                }
                _ => None,
            };

            let unbox_variant = if target_payload.variant.is_some() {
                let payload_type = parse_type(target_payload.ty)?;
                quote! {
                    let payload: &#krate::#payload_type = ::core::convert::AsRef::as_ref(payload);
                }
            } else {
                quote! {}
            };

            quote! {
                ::core::option::Option::Some(|update: &#krate::Update| -> bool {
                    let ::core::option::Option::Some(payload) = update.#field.as_ref() else {
                        return false;
                    };
                    let payload: &#krate::#field_type = ::core::convert::AsRef::as_ref(payload);
                    #select_variant
                    #unbox_variant
                    #pred_path(payload)
                })
            }
        }
        _ => quote! { ::core::option::Option::None },
    };

    let extract_payload = if let Some(payload) = payload_for_handler {
        let field_type_str = trigger.payload_enum.unwrap_or(payload.ty);
        let field_type = parse_type(field_type_str)?;
        let unbox_field = quote! {
            let payload: &#krate::#field_type = ::core::convert::AsRef::as_ref(payload);
        };
        let select_variant = match (payload.variant, trigger.payload_enum) {
            (Some(variant), Some(enum_ty)) => {
                let enum_ident = format_ident!("{}", enum_ty);
                let variant = format_ident!("{}", variant);
                Some(quote! {
                    let payload = match payload {
                        #krate::#enum_ident::#variant(inner) => inner,
                        _ => return ::core::option::Option::None,
                    };
                })
            }
            _ => None,
        };
        let unbox_variant = if payload.variant.is_some() {
            let payload_type = parse_type(payload.ty)?;
            quote! {
                let payload: &#krate::#payload_type = ::core::convert::AsRef::as_ref(payload);
            }
        } else {
            quote! {}
        };
        Some(quote! {
            let payload = update.#field.as_ref()?;
            #unbox_field
            #select_variant
            #unbox_variant
            let payload = ::core::clone::Clone::clone(payload);
        })
    } else {
        None
    };

    let extract_bot = if args.takes_bot {
        Some(quote! { let bot = ::core::clone::Clone::clone(bot); })
    } else {
        None
    };

    let mut extract_path: Vec<TokenStream2> = Vec::new();
    let mut extract_state: Vec<TokenStream2> = Vec::new();
    let mut path_counter = 0usize;
    let mut state_counter = 0usize;

    let call_args: Vec<TokenStream2> = function
        .sig
        .inputs
        .iter()
        .zip(args.kinds.iter())
        .map(|(arg, kind)| -> syn::Result<TokenStream2> {
            Ok(match kind {
                ArgKind::Bot => quote! { bot },
                ArgKind::Payload => quote! { payload },
                ArgKind::Path(mode) => {
                    let FnArg::Typed(pat) = arg else { unreachable!() };
                    let ty: &Type = &pat.ty;
                    let var = format_ident!("__surfgram_path_{}", path_counter);
                    path_counter += 1;

                    let tokens = match mode {
                        PathMode::Required => {
                            let inner = path_inner_type(ty)?;
                            quote! {
                                let #var: #ty = match #krate::Path::<#inner>::from_captures(captures) {
                                    ::core::option::Option::Some(p) => p,
                                    ::core::option::Option::None => {
                                        return ::core::option::Option::None;
                                    }
                                };
                            }
                        }
                        PathMode::Optional => {
                            let inner_path = first_type_arg(&["Option"], ty)?;
                            let inner = path_inner_type(inner_path)?;
                            quote! {
                                let #var: #ty = #krate::Path::<#inner>::from_captures(captures);
                            }
                        }
                        PathMode::Result => {
                            let inner_path = first_type_arg(&["Result"], ty)?;
                            let inner = path_inner_type(inner_path)?;
                            quote! {
                                let #var: #ty = #krate::Path::<#inner>::try_from_captures(captures);
                            }
                        }
                    };
                    extract_path.push(tokens);
                    quote! { #var }
                }
                ArgKind::State => {
                    let FnArg::Typed(pat) = arg else { unreachable!() };
                    let ty: &Type = &pat.ty;
                    let var = format_ident!("__surfgram_state_{}", state_counter);
                    state_counter += 1;
                    extract_state.push(quote! {
                        let #var: #ty = match <#ty as #krate::FromState>::from_state(ctx) {
                            ::core::option::Option::Some(value) => value,
                            ::core::option::Option::None => {
                                #krate::__private::tracing::error!(
                                    handler = %#handler_name_str,
                                    state = ::core::stringify!(#ty),
                                    "handler requires state (use `Bot::state(...)`)"
                                );
                                return ::core::option::Option::None;
                            }
                        };
                    });
                    quote! { #var }
                }
            })
        })
        .collect::<syn::Result<Vec<_>>>()?;

    let await_handler = handler_await(function, &call_args)?;

    Ok(quote! {
        #function

        #[doc(hidden)]
        fn #dispatch(
            update: &#krate::Update,
            bot: &#krate::Bot,
            captures: &#krate::Captures,
            ctx: &#krate::Context,
        ) -> ::core::option::Option<#krate::HandlerFuture> {
            #extract_payload
            #extract_bot
            #(#extract_path)*
            #(#extract_state)*
            ::core::option::Option::Some(::std::boxed::Box::pin(async move {
                #await_handler
            }))
        }

        #krate::__private::inventory::submit! {
            #krate::Handler {
                name: ::core::stringify!(#name),
                trigger: #trigger_str,
                pattern: #pattern_tokens,
                predicate: #predicate_tokens,
                priority: #priority,
                dispatch: #dispatch,
            }
        }
    })
}

enum HandlerRoute {
    Classic,
    Plugin,
    Mixed(Span),
}

fn handler_route(function: &ItemFn, payload_types: &[&str]) -> HandlerRoute {
    let mut has_plugin = false;
    let mut has_classic_only = false;
    let mut mixed_span = None;

    for arg in &function.sig.inputs {
        let FnArg::Typed(pat) = arg else {
            continue;
        };
        let ty = &*pat.ty;
        let Some(name) = type_name(ty) else {
            continue;
        };
        let path_like = is_path_like(&name, ty);
        let is_payload = payload_types.contains(&name.as_str());
        let is_bot = name == "Bot";
        let plugin = is_plugin_extractor(ty);

        if path_like || (!is_payload && !is_bot && !plugin) {
            has_classic_only = true;
            mixed_span.get_or_insert_with(|| ty.span());
        }
        if plugin {
            has_plugin = true;
            mixed_span.get_or_insert_with(|| ty.span());
        }
    }

    match (has_plugin, has_classic_only) {
        (true, true) => {
            HandlerRoute::Mixed(mixed_span.unwrap_or_else(|| function.sig.ident.span()))
        }
        (true, false) => HandlerRoute::Plugin,
        (false, _) => HandlerRoute::Classic,
    }
}

fn type_name(ty: &Type) -> Option<String> {
    let Type::Path(p) = ty else { return None };
    p.path.segments.last().map(|s| s.ident.to_string())
}

fn is_path_like(name: &str, ty: &Type) -> bool {
    let Type::Path(p) = ty else { return false };
    let Some(seg) = p.path.segments.last() else {
        return false;
    };
    path_mode(name, seg).is_some() || name == "Path"
}

/// Generic extractors like `Flow<T>` are resolved via [`surfgram::FromContext`]
/// by macro-kit. Plain/non-generic unknown types stay on the classic path where
/// they resolve as [`surfgram::FromState`].
fn is_plugin_extractor(ty: &Type) -> bool {
    let Type::Path(p) = ty else {
        return false;
    };
    let Some(seg) = p.path.segments.last() else {
        return false;
    };
    if !matches!(seg.arguments, PathArguments::AngleBracketed(_)) {
        return false;
    }
    // Only known generic plugin extractors go through FromContext.
    // Generic user state (e.g. Arc<T>) must stay on the FromState path.
    matches!(seg.ident.to_string().as_str(), "Flow")
}

fn expand_ctx(
    trigger: &Trigger,
    attr: TokenStream2,
    function: &ItemFn,
) -> syn::Result<TokenStream2> {
    let kit_trigger = surfgram_macro_kit::trigger(trigger.field).ok_or_else(|| {
        syn::Error::new(
            function.sig.ident.span(),
            format!("no trigger `{}` in surfgram-macro-kit", trigger.field),
        )
    })?;

    let mut handler =
        surfgram_macro_kit::HandlerBuilder::for_trigger(kit_trigger, quote! { #function })?;
    handler.crate_path(runtime_crate_path());
    handler.pattern(attr)?;
    Ok(handler.build())
}

fn path_inner_type(ty: &Type) -> syn::Result<Type> {
    let Type::Path(p) = ty else {
        return Err(syn::Error::new(ty.span(), "expected `Path<T>`"));
    };
    let seg = p
        .path
        .segments
        .last()
        .ok_or_else(|| syn::Error::new(ty.span(), "expected `Path<T>`"))?;
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return Err(syn::Error::new(
            ty.span(),
            "`Path` needs a type argument: `Path<(i64, String)>` or `Path<Struct>`",
        ));
    };
    match args.args.first() {
        Some(GenericArgument::Type(t)) => Ok(t.clone()),
        _ => Err(syn::Error::new(
            ty.span(),
            "`Path` needs a type argument: `Path<(i64, String)>` or `Path<Struct>`",
        )),
    }
}

fn first_type_arg<'a>(wrappers: &[&str], ty: &'a Type) -> syn::Result<&'a Type> {
    let Type::Path(p) = ty else {
        return Err(syn::Error::new(ty.span(), "expected wrapper type"));
    };
    let seg = p
        .path
        .segments
        .last()
        .ok_or_else(|| syn::Error::new(ty.span(), "expected wrapper type"))?;
    let seg_name = seg.ident.to_string();
    if !wrappers.iter().any(|w| *w == seg_name) {
        return Err(syn::Error::new(ty.span(), "unexpected wrapper type"));
    }
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return Err(syn::Error::new(ty.span(), "expected generic arguments"));
    };
    for a in &args.args {
        if let GenericArgument::Type(t) = a {
            return Ok(t);
        }
    }
    Err(syn::Error::new(ty.span(), "expected type argument"))
}

fn find_payload_arg_span(function: &ItemFn, type_name: &str) -> Option<Span> {
    function.sig.inputs.iter().find_map(|arg| {
        let FnArg::Typed(pat) = arg else { return None };
        let Type::Path(p) = &*pat.ty else { return None };
        let name = p.path.segments.last()?.ident.to_string();
        (name == type_name).then(|| pat.ty.span())
    })
}

fn parse_type(s: &str) -> syn::Result<Type> {
    syn::parse_str::<Type>(s).map_err(|e| {
        syn::Error::new(
            Span::call_site(),
            format!("unsupported payload type `{s}`: {e}"),
        )
    })
}
