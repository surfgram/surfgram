//! Derive macro for `surfgram-callback-codec`.
//!
//! This crate is re-exported by `surfgram-callback-codec`; depend on
//! `surfgram-callback-codec` (or enable the `callback-codec` feature on the
//! `surfgram` facade) instead of using this crate directly.

mod callback;
mod crate_path;

use proc_macro::TokenStream;

/// Derives the typed callback codec.
#[proc_macro_derive(CallbackData, attributes(callback))]
pub fn derive_callback_data(input: TokenStream) -> TokenStream {
    match callback::expand(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
