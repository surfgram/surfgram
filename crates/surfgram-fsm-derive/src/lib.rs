//! Derive and attribute macros for `surfgram-fsm`.
//!
//! This crate is re-exported by `surfgram-fsm`; depend on `surfgram-fsm` (or
//! enable the `fsm` feature on the `surfgram` facade) instead of using this
//! crate directly.

mod crate_path;
mod fsm;

use proc_macro::TokenStream;

/// `#[on_state(Registration::Age { name })]`: runs the handler when the user is in a
/// matching state. The handler must take a `Flow<..>` argument; the variables the
/// pattern binds are available in the body.
#[proc_macro_attribute]
pub fn on_state(attr: TokenStream, item: TokenStream) -> TokenStream {
    match fsm::expand_on_state(attr.into(), item.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Marks an enum as a finite-state machine for `Flow<..>`. Fields of the variants
/// must be `Clone`.
#[proc_macro_derive(Fsm)]
pub fn derive_fsm(input: TokenStream) -> TokenStream {
    match fsm::expand_fsm(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
