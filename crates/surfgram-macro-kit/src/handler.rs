use crate::{trigger_for_payload, Payload, Trigger};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};
use syn::{FnArg, ItemFn, LitStr, Pat, PatType, Type};

/// A handler argument after the first one: built by `FromContext` before the handler runs.
pub struct Extractor {
    /// Variable holding the extracted value inside the generated matcher; usable in
    /// [`HandlerBuilder::require`] conditions.
    pub var: Ident,
    /// The name the handler gave the argument, if it is a plain identifier; usable in
    /// [`HandlerBuilder::prelude`] statements.
    pub arg: Option<Ident>,
    pub ty: Type,
}

/// Turns `async fn handler(payload: Payload, extractors...)` into a registered handler.
///
/// The generated *matcher* decides whether the handler applies to an update: it picks
/// the payload out of `Update`, checks the pattern, builds the extractors with
/// `FromContext` and evaluates the conditions added with [`require`](Self::require).
pub struct HandlerBuilder {
    function: ItemFn,
    trigger: &'static Trigger<'static>,
    payload: &'static Payload<'static>,
    pattern: Option<LitStr>,
    extractors: Vec<Extractor>,
    requirements: Vec<TokenStream>,
    prelude: Vec<TokenStream>,
    crate_path: syn::Path,
}

impl HandlerBuilder {
    /// For a macro of a known kind of update (`on_message`).
    pub fn for_trigger(trigger: &'static Trigger<'static>, item: TokenStream) -> syn::Result<Self> {
        let function: ItemFn = syn::parse2(item)?;
        Self::new(function, Some(trigger))
    }

    /// For a macro that works for any update: the kind is derived from the type of
    /// the first argument (`Message` -> `message`).
    pub fn for_first_argument(item: TokenStream) -> syn::Result<Self> {
        let function: ItemFn = syn::parse2(item)?;
        Self::new(function, None)
    }

    fn new(function: ItemFn, trigger: Option<&'static Trigger<'static>>) -> syn::Result<Self> {
        if function.sig.asyncness.is_none() {
            return Err(syn::Error::new_spanned(
                &function.sig,
                "a handler must be an `async fn`",
            ));
        }

        let mut args = function.sig.inputs.iter();
        let Some(first) = args.next() else {
            return Err(syn::Error::new_spanned(
                &function.sig,
                "a handler takes the update payload as its first argument",
            ));
        };
        let payload_type = type_name(&typed(first)?.ty)?;

        let trigger = match trigger {
            Some(trigger) => trigger,
            None => trigger_for_payload(&payload_type).ok_or_else(|| {
                syn::Error::new_spanned(
                    first,
                    format!("`{payload_type}` is not the payload of any update"),
                )
            })?,
        };
        let payload = trigger
            .payloads
            .iter()
            .find(|p| p.ty == payload_type)
            .ok_or_else(|| {
                let expected: Vec<&str> = trigger.payloads.iter().map(|p| p.ty).collect();
                syn::Error::new_spanned(
                    first,
                    format!(
                        "`{}` handlers take one of: {}",
                        trigger.field,
                        expected.join(", ")
                    ),
                )
            })?;

        let mut extractors = Vec::new();
        for (index, arg) in args.enumerate() {
            let arg = typed(arg)?;
            extractors.push(Extractor {
                var: format_ident!("__surfgram_arg_{}", index),
                arg: match &*arg.pat {
                    Pat::Ident(pat) => Some(pat.ident.clone()),
                    _ => None,
                },
                ty: (*arg.ty).clone(),
            });
        }

        Ok(Self {
            function,
            trigger,
            payload,
            pattern: None,
            extractors,
            requirements: Vec::new(),
            prelude: Vec::new(),
            crate_path: syn::parse_quote!(::surfgram),
        })
    }

    pub fn trigger(&self) -> &'static Trigger<'static> {
        self.trigger
    }

    /// Applies the macro argument as a text pattern (`"/start"`, `"buy:*"`).
    /// An empty argument means no pattern.
    pub fn pattern(&mut self, attr: TokenStream) -> syn::Result<()> {
        if attr.is_empty() {
            return Ok(());
        }
        let pattern: LitStr = syn::parse2(attr)?;
        if self.payload.filter.is_none() {
            return Err(syn::Error::new(
                pattern.span(),
                format!(
                    "`{}` handlers taking `{}` cannot be filtered by a pattern",
                    self.trigger.field, self.payload.ty
                ),
            ));
        }
        self.pattern = Some(pattern);
        Ok(())
    }

    /// The extractor whose type is named `type_name` (`"Flow"` finds `Flow<State>`).
    pub fn extractor(&self, type_name: &str) -> Option<&Extractor> {
        self.extractors.iter().find(|e| match &e.ty {
            Type::Path(path) => path
                .path
                .segments
                .last()
                .is_some_and(|segment| segment.ident == type_name),
            _ => false,
        })
    }

    /// Adds a condition (a `bool` expression) the update must satisfy for the handler to
    /// run. It may use the extractor variables. Handlers with conditions win over
    /// handlers without, but lose to handlers with a pattern.
    pub fn require(&mut self, condition: TokenStream) {
        self.requirements.push(condition);
    }

    /// Adds a statement at the start of the handler's body, for example one that
    /// binds variables the handler uses.
    pub fn prelude(&mut self, statement: TokenStream) {
        self.prelude.push(statement);
    }

    /// Overrides the runtime crate path used in generated code.
    ///
    /// Defaults to `::surfgram`. Set this when the crate is renamed in `Cargo.toml`.
    pub fn crate_path(&mut self, path: syn::Path) {
        self.crate_path = path;
    }

    /// The handler function plus its matcher and registration.
    pub fn build(self) -> TokenStream {
        let Self {
            function,
            trigger,
            payload,
            pattern,
            extractors,
            requirements,
            prelude,
            crate_path,
        } = self;
        let krate = &crate_path;

        let name = function.sig.ident.clone();
        let matcher = format_ident!("__surfgram_match_{}", name);
        let field = format_ident!("{}", trigger.field);
        let trigger_name = trigger.field;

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
                        _ => return ::core::option::Option::None,
                    };
                    #unbox
                })
            }
            _ => None,
        };

        let pattern_check = match (&pattern, &payload.filter) {
            (Some(pattern), Some(filter)) => {
                let filter_field = format_ident!("{}", filter.field);
                let text = if filter.optional {
                    quote! { payload.#filter_field.as_deref() }
                } else {
                    quote! { ::core::option::Option::Some(payload.#filter_field.as_str()) }
                };
                Some(quote! {
                    if !#krate::__private::matches_pattern_with_bot(#text, #pattern, ctx.bot().runtime_config().bot_username.as_deref()) {
                        return ::core::option::Option::None;
                    }
                })
            }
            _ => None,
        };

        let priority: u8 = if pattern.is_some() {
            2
        } else if !requirements.is_empty() {
            1
        } else {
            0
        };

        let extract = extractors.iter().map(|e| {
            let var = &e.var;
            let ty = &e.ty;
            quote! {
                let #var = <#ty as #krate::FromContext>::from_context(&ctx).await?;
            }
        });
        let vars: Vec<&Ident> = extractors.iter().map(|e| &e.var).collect();

        let attrs = &function.attrs;
        let vis = &function.vis;
        let sig = &function.sig;
        let stmts = &function.block.stmts;

        quote! {
            #(#attrs)*
            #vis #sig {
                #(#prelude)*
                #(#stmts)*
            }

            #[doc(hidden)]
            #[allow(unused_variables)]
            fn #matcher(
                ctx: ::std::sync::Arc<#krate::Context>,
            ) -> #krate::BoxFuture<'static, ::core::option::Option<#krate::HandlerFuture>> {
                ::std::boxed::Box::pin(async move {
                    let payload = ctx.update().#field.as_ref()?;
                    #unbox_field
                    #select_variant
                    #pattern_check
                    let payload = ::core::clone::Clone::clone(payload);
                    #(#extract)*
                    #(
                        if !(#requirements) {
                            return ::core::option::Option::None;
                        }
                    )*
                    ::core::option::Option::Some(::std::boxed::Box::pin(async move {
                        #krate::__private::__surfgram_log_handler_result(
                            ::core::stringify!(#name),
                            #name(payload, #(#vars),*).await,
                        );
                    }) as #krate::HandlerFuture)
                })
            }

            #krate::__private::inventory::submit! {
                #krate::plugin::Handler {
                    name: ::core::stringify!(#name),
                    trigger: #trigger_name,
                    priority: #priority,
                    matcher: #matcher,
                }
            }
        }
    }
}

fn typed(arg: &FnArg) -> syn::Result<&PatType> {
    match arg {
        FnArg::Typed(typed) => Ok(typed),
        FnArg::Receiver(receiver) => Err(syn::Error::new_spanned(
            receiver,
            "a handler cannot take `self`",
        )),
    }
}

fn type_name(ty: &Type) -> syn::Result<String> {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
            .ok_or_else(|| syn::Error::new_spanned(ty, "unsupported argument type")),
        other => Err(syn::Error::new_spanned(
            other,
            "the first argument must be an owned type such as `Message`",
        )),
    }
}
