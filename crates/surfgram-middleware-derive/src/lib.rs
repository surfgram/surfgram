//! Proc-macro for `surfgram-middleware` (`#[middleware]`).
//! Re-exported by `surfgram-middleware`.

mod crate_path;
mod middleware;

use proc_macro::TokenStream;

/// Registers an async function as middleware.
#[proc_macro_attribute]
pub fn middleware(attr: TokenStream, item: TokenStream) -> TokenStream {
    match middleware::expand(attr.into(), item.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
