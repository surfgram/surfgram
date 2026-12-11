//! Generates `prelude_exports.rs`: the trigger macros that
//! `surfgram::prelude` re-exports.
//!
//! The set of triggers is derived from `Update`, so the prelude must be
//! generated as well — otherwise a new update type would silently be missing
//! from `use surfgram::prelude::*;`.

use super::{GeneratedFile, Generator};
use crate::ir::Ir;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

pub struct PreludeExportsGenerator;

impl Generator for PreludeExportsGenerator {
    fn generate(&self, ir: &Ir) -> Vec<GeneratedFile> {
        let mut names: Vec<String> = ir
            .triggers
            .iter()
            .map(|t| format!("on_{}", t.field))
            .collect();
        names.sort();

        let tokens = if names.is_empty() {
            TokenStream::new()
        } else {
            let idents = names.iter().map(|n| format_ident!("{}", n));
            quote! {
                pub use crate::{ #(#idents),* };
            }
        };

        vec![GeneratedFile {
            path: "prelude_exports.rs".into(),
            preamble: String::new(),
            tokens,
        }]
    }
}
