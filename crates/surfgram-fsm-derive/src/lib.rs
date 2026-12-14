//! Proc-macros for `surfgram-fsm` (`#[derive(Fsm)]`, `#[on_state]`).
//! Re-exported by `surfgram-fsm`.

mod crate_path;
mod fsm;

use proc_macro::TokenStream;

/// Matches a handler by FSM state pattern.
#[proc_macro_attribute]
pub fn on_state(attr: TokenStream, item: TokenStream) -> TokenStream {
    match fsm::expand_on_state(attr.into(), item.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Derives FSM state support.
#[proc_macro_derive(Fsm)]
pub fn derive_fsm(input: TokenStream) -> TokenStream {
    match fsm::expand_fsm(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
