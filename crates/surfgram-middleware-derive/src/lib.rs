//! Attribute macro for `surfgram-middleware`.
//!
//! This crate is re-exported by `surfgram-middleware`; depend on
//! `surfgram-middleware` (or enable the `middleware` feature on the `surfgram`
//! facade) instead of using this crate directly.

mod crate_path;
mod middleware;

use proc_macro::TokenStream;

/// Runs before the handlers of an update. Returning `Some(value)` injects
/// `value` into handlers of that update; returning `None` blocks it.
#[proc_macro_attribute]
pub fn middleware(attr: TokenStream, item: TokenStream) -> TokenStream {
    match middleware::expand(attr.into(), item.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
