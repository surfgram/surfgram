//! Generates `triggers.rs`: the table of triggers (`TRIGGERS`) that
//! `surfgram-macro-kit` uses to expand handlers.

use super::{GeneratedFile, Generator};
use crate::ir::{Ir, IrPayload, IrTrigger};
use proc_macro2::TokenStream;
use quote::quote;

pub struct TriggerTableGenerator;

impl Generator for TriggerTableGenerator {
    fn generate(&self, ir: &Ir) -> Vec<GeneratedFile> {
        let triggers: Vec<TokenStream> = ir.triggers.iter().map(gen_trigger).collect();
        vec![GeneratedFile {
            path: "triggers.rs".into(),
            preamble: String::new(),
            tokens: quote! {
                /// Every kind of update a handler can subscribe to, derived from `Update`.
                pub static TRIGGERS: &[Trigger<'static>] = &[ #(#triggers),* ];
            },
        }]
    }
}

fn gen_trigger(t: &IrTrigger) -> TokenStream {
    let field = t.field.as_str();
    let boxed = t.boxed;
    let payload_enum = opt_str(&t.payload_enum);
    let payloads: Vec<TokenStream> = t.payloads.iter().map(gen_payload).collect();
    quote! {
        Trigger {
            field: #field,
            boxed: #boxed,
            payload_enum: #payload_enum,
            payloads: &[ #(#payloads),* ],
        }
    }
}

fn gen_payload(p: &IrPayload) -> TokenStream {
    let ty = p.ty.as_str();
    let variant = opt_str(&p.variant);
    let variant_boxed = p.variant_boxed;
    let filter = match &p.filter {
        Some(f) => {
            let field = f.field.as_str();
            let optional = f.optional;
            quote! { Some(Filter { field: #field, optional: #optional }) }
        }
        None => quote! { None },
    };
    quote! {
        Payload { ty: #ty, variant: #variant, variant_boxed: #variant_boxed, filter: #filter }
    }
}

fn opt_str(value: &Option<String>) -> TokenStream {
    match value {
        Some(s) => quote! { Some(#s) },
        None => quote! { None },
    }
}
