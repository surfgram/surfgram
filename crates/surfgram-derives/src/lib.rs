//! Derive and attribute macros for surfgram plugins.
//!
//! The crate is built on top of [`surfgram_macro_kit`]: handler macros reuse its
//! [`HandlerBuilder`](surfgram_macro_kit::HandlerBuilder), and the derives use
//! the same update/trigger metadata.
//!
//! * [`Fsm`] and [`on_state`] belong to `surfgram-fsm`;
//! * [`middleware`] belongs to `surfgram-middleware`;
//! * [`CallbackData`] belongs to `surfgram-callback-codec`.
//!
//! Enable the corresponding feature on the `surfgram` facade to re-export the
//! macros (and runtime types) from there:
//!
//! ```toml
//! surfgram = { version = "0.1", features = ["fsm", "middleware", "callback-codec"] }
//! ```
//!
//! ```ignore
//! #[derive(surfgram::Fsm)]
//! enum Registration { Name, Age { name: String } }
//!
//! #[surfgram::middleware]
//! async fn authenticate(message: Message) -> Option<User> { ... }
//!
//! #[derive(surfgram::CallbackData)]
//! #[callback(prefix = "product", version = 1)]
//! enum ProductCallback {
//!     Open { id: u64 },
//! }
//! ```
//!
//! A plugin crate can also be depended on directly; the macro then resolves
//! that crate instead of the facade re-export.

mod callback;
mod crate_path;
mod fsm;
mod middleware;

use proc_macro::TokenStream;

/// Runs before the handlers of an update. Returning `Some(value)` injects
/// `value` into handlers of that update; returning `None` blocks it.
///
/// The kind of update comes from the type of the payload argument (`Message` ->
/// `message`). The optional argument sets the order: higher runs first.
///
/// ```ignore
/// #[surfgram_middleware::middleware(order = 10)]
/// async fn authenticate(message: Message) -> Option<User> { ... }
/// ```
#[proc_macro_attribute]
pub fn middleware(attr: TokenStream, item: TokenStream) -> TokenStream {
    match middleware::expand(attr.into(), item.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// `#[on_state(Registration::Age { name })]`: runs the handler when the user is in a
/// matching state. The handler must take a `Flow<..>` argument; the variables the
/// pattern binds are available in the body.
///
/// The kind of update comes from the type of the first argument (`Message` -> `message`).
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

/// Derives the typed callback codec.
#[proc_macro_derive(CallbackData, attributes(callback))]
pub fn derive_callback_data(input: TokenStream) -> TokenStream {
    match callback::expand(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
