//! Building blocks for attribute macros that handle Bot API updates.
//!
//! The built-in `#[on_message]`, `#[on_callback_query]`, ... and the macros of
//! plugins (`#[on_state]`) are all made with [`HandlerBuilder`]:
//!
//! ```ignore
//! #[proc_macro_attribute]
//! pub fn on_state(attr: TokenStream, item: TokenStream) -> TokenStream {
//!     let mut handler = HandlerBuilder::for_first_argument(item.into())?;
//!     handler.require(quote! { /* a condition that may use the extractor variables */ });
//!     handler.build().into()
//! }
//! ```
//!
//! The table of update kinds ([`TRIGGERS`]) is generated from the fields of `Update`.

mod handler;

pub use handler::{Extractor, HandlerBuilder};

/// The text field a pattern is matched against.
pub struct Filter<'a> {
    pub field: &'a str,
    pub optional: bool,
}

/// A type a handler may take as its first argument.
pub struct Payload<'a> {
    pub ty: &'a str,
    /// Enum variant to select when the update field is an enum and `ty` is one of its variants.
    pub variant: Option<&'a str>,
    pub variant_boxed: bool,
    pub filter: Option<Filter<'a>>,
}

/// One kind of update: a field of `Update`.
pub struct Trigger<'a> {
    pub field: &'a str,
    pub boxed: bool,
    pub payload_enum: Option<&'a str>,
    pub payloads: &'a [Payload<'a>],
}

include!(concat!(env!("OUT_DIR"), "/kit/triggers.rs"));

/// The trigger for an update field (`"message"`).
pub fn trigger(field: &str) -> Option<&'static Trigger<'static>> {
    TRIGGERS.iter().find(|t| t.field == field)
}

/// The trigger a payload type belongs to. A type may be the payload of several
/// updates (`Message`: `message`, `edited_message`, ...); the field named like the
/// type wins, otherwise the shortest field name.
pub fn trigger_for_payload(ty: &str) -> Option<&'static Trigger<'static>> {
    let snake = to_snake(ty);
    let mut candidates: Vec<&'static Trigger<'static>> = TRIGGERS
        .iter()
        .filter(|t| t.payloads.iter().any(|p| p.ty == ty))
        .collect();
    candidates.sort_by(|a, b| {
        (a.field != snake, a.field.len(), a.field).cmp(&(b.field != snake, b.field.len(), b.field))
    });
    candidates.into_iter().next()
}

fn to_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}
