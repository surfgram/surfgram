//! Proc-macro for `surfgram-callback-codec` (`#[derive(CallbackData)]`).
//! Re-exported by `surfgram-callback-codec`.

mod callback;
mod crate_path;

use proc_macro::TokenStream;

/// Derives `CallbackData`.
#[proc_macro_derive(CallbackData, attributes(callback))]
pub fn derive_callback_data(input: TokenStream) -> TokenStream {
    match callback::expand(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
