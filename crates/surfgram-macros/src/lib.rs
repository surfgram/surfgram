//! Attribute macros of surfgram: `#[bot]` and one `#[on_<update>]` per kind of update.

use proc_macro::TokenStream;

mod bot;
mod expand;
mod handler;

use expand::{expand, Filter, Payload, Trigger};

include!(concat!(env!("OUT_DIR"), "/macros/triggers.rs"));

#[proc_macro_attribute]
pub fn bot(attr: TokenStream, item: TokenStream) -> TokenStream {
    bot::expand_bot(attr.into(), item.into()).into()
}
