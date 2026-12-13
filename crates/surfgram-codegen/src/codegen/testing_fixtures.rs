use super::ident::{make_ident, make_ident_with_rename, parse_type};
use super::{GeneratedFile, Generator};
use crate::ir::{Ir, IrEnum, IrField, IrType};
use crate::naming::to_snake_case;
use proc_macro2::TokenStream;
use quote::quote;
use std::path::PathBuf;

pub struct TestingFixturesGenerator;

impl Generator for TestingFixturesGenerator {
    fn generate(&self, ir: &Ir) -> Vec<GeneratedFile> {
        let mut items: Vec<TokenStream> = Vec::new();

        for ty in &ir.types {
            if let Some(ts) = gen_for_type(ty, ir) {
                items.push(ts);
            }
        }

        vec![GeneratedFile {
            path: PathBuf::from("testing_fixtures.rs"),
            preamble: "#[allow(unused_imports)]\nuse surfgram::types::*;\n".to_string(),
            tokens: quote! {
                #(#items)*
            },
        }]
    }
}

fn gen_for_type(ty: &IrType, ir: &Ir) -> Option<TokenStream> {
    let IrType::Struct(s) = ty else { return None };
    if s.binary || s.fields.is_empty() || s.fields.iter().any(|f| f.flatten) {
        return None;
    }

    let single_values: Vec<&IrEnum> = ir
        .types
        .iter()
        .filter_map(|t| match t {
            IrType::Enum(e) if e.is_single_value() => Some(e),
            _ => None,
        })
        .collect();
    let is_fixed = |f: &IrField| single_values.iter().any(|e| e.name == f.rust_type);
    let is_arg = |f: &IrField| f.is_required_arg() && !is_fixed(f);

    let has_args = s.fields.iter().any(&is_arg);
    let is_defaultable = ir.defaultable.contains(&s.name);
    if !has_args && !is_defaultable {
        return None;
    }

    let type_name = make_ident(&s.name);
    let wrapper_name = make_ident(&format!("{}Fixture", s.name));
    let ctor_name = make_ident(&to_snake_case(&s.name));

    let ctor_args: Vec<TokenStream> = s
        .fields
        .iter()
        .filter(|f| is_arg(f))
        .map(|f| {
            let id = make_ident_with_rename(&f.name).0;
            let ty = parse_type(&f.rust_type);
            quote! { #id: impl Into<#ty> }
        })
        .collect();

    let inits: Vec<TokenStream> = s
        .fields
        .iter()
        .map(|f| {
            let id = make_ident_with_rename(&f.name).0;
            if is_arg(f) {
                quote! { #id: #id.into(), }
            } else if let Some(b) = f.bool_const {
                let v = if f.is_required { b } else { !b };
                quote! { #id: #v, }
            } else if is_fixed(f) {
                quote! { #id: Default::default(), }
            } else if f.rust_type.starts_with("Option<") {
                quote! { #id: None, }
            } else {
                quote! { #id: Default::default(), }
            }
        })
        .collect();

    let setters: Vec<TokenStream> = s
        .fields
        .iter()
        .filter(|f| f.bool_const.is_none() && f.rust_type.starts_with("Option<"))
        .map(gen_setter)
        .collect();

    let ctor_doc = format!("Creates a test fixture for [`{}`].", s.name);
    let wrapper_doc = format!("Fluent test fixture builder for [`{}`].", s.name);

    Some(quote! {
        #[doc = #ctor_doc]
        #[allow(clippy::too_many_arguments)]
        pub fn #ctor_name(#(#ctor_args),*) -> #wrapper_name {
            #wrapper_name {
                value: #type_name { #(#inits)* }
            }
        }

        #[doc = #wrapper_doc]
        #[derive(Debug, Clone)]
        pub struct #wrapper_name {
            value: #type_name,
        }

        impl #wrapper_name {
            /// Returns the built value.
            pub fn build(self) -> #type_name {
                self.value
            }

            #(#setters)*
        }

        impl From<#wrapper_name> for #type_name {
            fn from(value: #wrapper_name) -> Self {
                value.value
            }
        }
    })
}

fn gen_setter(f: &IrField) -> TokenStream {
    let (id, renamed) = make_ident_with_rename(&f.name);
    let method_name = if renamed || is_keyword_like(&f.name) {
        format!("{}_", f.name)
    } else {
        f.name.clone()
    };
    let method = make_ident(&method_name);
    let inner = f
        .rust_type
        .strip_prefix("Option<")
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(&f.rust_type);

    let (accept, construct) =
        if let Some(unboxed) = inner.strip_prefix("Box<").and_then(|s| s.strip_suffix('>')) {
            (unboxed, quote! { ::std::boxed::Box::new(value.into()) })
        } else {
            (inner, quote! { value.into() })
        };

    let ty = parse_type(accept);
    quote! {
        pub fn #method(mut self, value: impl Into<#ty>) -> Self {
            self.value.#id = Some(#construct);
            self
        }
    }
}

fn is_keyword_like(name: &str) -> bool {
    matches!(
        name,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "try"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "union"
    )
}
