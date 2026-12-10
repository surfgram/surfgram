use super::request;
use super::GeneratedFile;
use super::Generator;
use crate::ir::{Ir, IrStruct};
use proc_macro2::TokenStream;
use quote::quote;
use std::path::PathBuf;

pub struct TestingGenerator;

impl Generator for TestingGenerator {
    fn generate(&self, ir: &Ir) -> Vec<GeneratedFile> {
        let mut on_methods: Vec<TokenStream> = Vec::new();
        let mut inspect_methods: Vec<TokenStream> = Vec::new();

        for m in &ir.methods {
            let Some(params) = request::buildable(ir, m) else {
                continue;
            };
            let (on, inspect) = gen_method(m, params);
            on_methods.push(on);
            inspect_methods.extend(inspect);
        }

        vec![
            GeneratedFile {
                path: PathBuf::from("testing_api_on.rs"),
                preamble: "#[allow(unused_imports)]\nuse crate::types::*;\n".to_string(),
                tokens: quote! {
                    impl crate::testing::MockBot {
                        #(#on_methods)*
                    }
                },
            },
            GeneratedFile {
                path: PathBuf::from("testing_api_inspect.rs"),
                preamble: "#[allow(unused_imports)]\nuse crate::types::*;\n".to_string(),
                tokens: quote! {
                    impl crate::testing::MockBot {
                        #(#inspect_methods)*
                    }
                },
            },
        ]
    }
}

fn gen_method(m: &crate::ir::IrMethod, params: &IrStruct) -> (TokenStream, Vec<TokenStream>) {
    let snake = request::method_fn(m);
    let on_name = quote::format_ident!("on_{}", snake);
    let last_name = quote::format_ident!("last_{}", snake);
    let calls_name = quote::format_ident!("{}_calls", snake);
    let params_ty = super::ident::make_ident(&params.name);
    let response_ty = super::ident::parse_type(&m.result);
    let method_name = &m.name;
    let doc_on = format!("Queues a response for the next `{}` call.", m.name);
    let doc_last = format!("Returns params of the last `{}` call, if any.", m.name);
    let doc_calls = format!("Returns params of all `{}` calls, in order.", m.name);

    let on = quote! {
        #[doc = #doc_on]
        pub fn #on_name(&self, response: impl Into<#response_ty>) -> &Self {
            self.transport.answer::<#params_ty>(response.into());
            self
        }
    };

    let inspect = vec![
        quote! {
            #[doc = #doc_last]
            pub fn #last_name(&self) -> ::core::option::Option<#params_ty> {
                self.transport.last::<#params_ty>()
            }
        },
        quote! {
            #[doc = #doc_calls]
            pub fn #calls_name(&self) -> ::std::vec::Vec<#params_ty> {
                let name = #method_name;
                self.transport
                    .calls()
                    .into_iter()
                    .filter(|call| call.method == name)
                    .map(|call| {
                        call.params_as::<#params_ty>().unwrap_or_else(|e| {
                            panic!("MockBot: failed to decode `{name}` params: {e}")
                        })
                    })
                    .collect()
            }
        },
    ];

    (on, inspect)
}
