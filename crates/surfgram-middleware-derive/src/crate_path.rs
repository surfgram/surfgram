//! Resolves the path to a plugin crate in the code that invokes a macro.
//!
//! A plugin can be used in two ways:
//!
//! * as a direct dependency (`surfgram-fsm = "..."`), possibly renamed;
//! * through the `surfgram` facade (`features = ["fsm"]`), where it is only a
//!   transitive dependency.
//!
//! In the first case the expansion must name the plugin crate itself; in the
//! second the plugin is reachable through its re-export in `surfgram`. The
//! plugin's own targets are handled by the `extern crate self as <crate>;`
//! declarations in the runtime crates.

use proc_macro2::{Ident, Span, TokenStream};
use proc_macro_crate::{crate_name, FoundCrate};
use quote::quote;

pub(crate) fn plugin(package: &str, facade_module: &str) -> TokenStream {
    let ident = Ident::new(&package.replace('-', "_"), Span::call_site());

    match crate_name(package) {
        // A direct dependency (the returned name accounts for renames) or the
        // plugin crate itself.
        Ok(FoundCrate::Name(name)) => {
            let name = Ident::new(&name.replace('-', "_"), Span::call_site());
            quote!(::#name)
        }
        Ok(FoundCrate::Itself) => quote!(::#ident),
        // Only the `surfgram` facade is available; use its re-export.
        Err(_) => {
            let facade = facade_ident();
            let module = Ident::new(facade_module, Span::call_site());
            quote!(::#facade::#module)
        }
    }
}

/// Name under which the `surfgram` facade is available (renames included).
fn facade_ident() -> Ident {
    match crate_name("surfgram") {
        Ok(FoundCrate::Name(name)) => Ident::new(&name.replace('-', "_"), Span::call_site()),
        _ => Ident::new("surfgram", Span::call_site()),
    }
}

/// Path to the runtime crate (`surfgram` facade or `surfgram-core`).
pub(crate) fn runtime() -> TokenStream {
    match crate_name("surfgram") {
        Ok(FoundCrate::Name(name)) => {
            let name = Ident::new(&name.replace('-', "_"), Span::call_site());
            quote!(::#name)
        }
        Ok(FoundCrate::Itself) => quote!(::surfgram),
        Err(_) => match crate_name("surfgram-core") {
            Ok(FoundCrate::Name(name)) => {
                let name = Ident::new(&name.replace('-', "_"), Span::call_site());
                quote!(::#name)
            }
            Ok(FoundCrate::Itself) => quote!(crate),
            Err(_) => quote!(::surfgram),
        },
    }
}
