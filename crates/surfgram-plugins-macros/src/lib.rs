//! Macros of the bundled plugins. `surfgram` re-exports them, so users write
//! `#[surfgram::on_state(..)]` and `#[derive(surfgram::Fsm)]`; the code they expand
//! to uses `::surfgram_plugins`.
//!
//! This is also the template for a plugin's macros: `HandlerBuilder` does the
//! handler plumbing, a plugin macro only adds its conditions and bindings.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use surfgram_macro_kit::HandlerBuilder;
use syn::parse::Parser;
use syn::{Data, DeriveInput, Fields, Pat};

/// `#[on_state(Registration::Age { name })]`: runs the handler when the user is in a
/// matching state. The handler must take a `Flow<..>` argument; the variables the
/// pattern binds are available in the body.
///
/// The kind of update comes from the type of the first argument (`Message` -> `message`).
#[proc_macro_attribute]
pub fn on_state(attr: TokenStream, item: TokenStream) -> TokenStream {
    match expand_on_state(attr.into(), item.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn expand_on_state(attr: TokenStream2, item: TokenStream2) -> syn::Result<TokenStream2> {
    let pattern = Pat::parse_multi.parse2(attr)?;
    let mut handler = HandlerBuilder::for_first_argument(item)?;

    let (var, arg) = {
        let flow = handler.extractor("Flow").ok_or_else(|| {
            syn::Error::new_spanned(&pattern, "`on_state` handlers need a `Flow<..>` argument")
        })?;
        let arg = flow.arg.clone().ok_or_else(|| {
            syn::Error::new_spanned(&flow.ty, "the `Flow` argument must be a plain identifier")
        })?;
        (flow.var.clone(), arg)
    };

    handler.require(quote! {
        ::core::matches!(#var.state(), ::core::option::Option::Some(#pattern))
    });
    handler.prelude(quote! {
        let ::core::option::Option::Some(#pattern) = #arg.snapshot() else {
            unreachable!("state matched but snapshot was missing");
        };
    });
    Ok(handler.build())
}

/// Marks an enum as a finite-state machine for `Flow<..>`. Fields of the variants
/// must be `Clone`.
#[proc_macro_derive(Fsm)]
pub fn derive_fsm(input: TokenStream) -> TokenStream {
    match expand_fsm(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn expand_fsm(input: TokenStream2) -> syn::Result<TokenStream2> {
    let item: DeriveInput = syn::parse2(input)?;
    if !item.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "`Fsm` does not support generic enums",
        ));
    }
    let Data::Enum(data) = &item.data else {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "`Fsm` can only be derived for enums",
        ));
    };

    let name = &item.ident;
    let arms = data.variants.iter().map(|variant| {
        let v = &variant.ident;
        match &variant.fields {
            Fields::Unit => quote! { Self::#v => Self::#v },
            Fields::Named(fields) => {
                let names: Vec<_> = fields
                    .named
                    .iter()
                    .map(|f| f.ident.clone().unwrap())
                    .collect();
                quote! {
                    Self::#v { #(#names),* } => Self::#v {
                        #(#names: ::core::clone::Clone::clone(#names)),*
                    }
                }
            }
            Fields::Unnamed(fields) => {
                let binds: Vec<_> = (0..fields.unnamed.len())
                    .map(|i| quote::format_ident!("field{}", i))
                    .collect();
                quote! {
                    Self::#v(#(#binds),*) => Self::#v(
                        #(::core::clone::Clone::clone(#binds)),*
                    )
                }
            }
        }
    });

    Ok(quote! {
        impl ::surfgram_plugins::Fsm for #name {
            fn duplicate(&self) -> Self {
                match self {
                    #(#arms),*
                }
            }
        }
    })
}
