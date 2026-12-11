use super::Pass;
use crate::ir::*;
use std::collections::HashMap;

/// Text fields a handler pattern can be matched against, by priority.
const FILTER_FIELDS: &[&str] = &["text", "data", "query", "invoice_payload", "question"];

/// Derives the handler triggers from `Update`: every optional field that holds
/// a struct (or an untagged enum of structs) is an update kind.
pub struct DeriveTriggers;

impl Pass for DeriveTriggers {
    fn run(&self, ir: &mut Ir) -> Result<(), String> {
        let types = type_map(&ir.types);
        let Some(IrType::Struct(update)) = types.get("Update") else {
            return Err("the schema has no `Update` struct".to_string());
        };

        let mut triggers = Vec::new();
        for f in &update.fields {
            if f.flatten || f.bool_const.is_some() {
                continue;
            }
            let Some(inner) = f
                .rust_type
                .strip_prefix("Option<")
                .and_then(|s| s.strip_suffix('>'))
            else {
                continue;
            };
            let (name, boxed) = unbox(inner);
            let Some((payload_enum, payloads)) = payloads_of(name, &types) else {
                continue;
            };
            triggers.push(IrTrigger {
                field: f.name.clone(),
                boxed,
                payload_enum,
                payloads,
            });
        }

        ir.triggers = triggers;
        Ok(())
    }
}

fn unbox(s: &str) -> (&str, bool) {
    match s.strip_prefix("Box<").and_then(|s| s.strip_suffix('>')) {
        Some(inner) => (inner, true),
        None => (s, false),
    }
}

fn payloads_of(
    name: &str,
    types: &HashMap<String, IrType>,
) -> Option<(Option<String>, Vec<IrPayload>)> {
    match types.get(name)? {
        IrType::Struct(s) => Some((
            None,
            vec![IrPayload {
                ty: s.name.clone(),
                variant: None,
                variant_boxed: false,
                filter: find_filter(s),
            }],
        )),
        IrType::Enum(e) if matches!(e.tag, IrEnumTag::Untagged) => {
            // The enum itself (no pattern possible), then one entry per struct variant.
            let mut payloads = vec![IrPayload {
                ty: e.name.clone(),
                variant: None,
                variant_boxed: false,
                filter: None,
            }];
            for v in &e.variants {
                let (inner, boxed) = unbox(&v.rust_type);
                if let Some(IrType::Struct(s)) = types.get(inner) {
                    payloads.push(IrPayload {
                        ty: s.name.clone(),
                        variant: Some(v.name.clone()),
                        variant_boxed: boxed,
                        filter: find_filter(s),
                    });
                }
            }
            if payloads.len() == 1 {
                return None;
            }
            Some((Some(e.name.clone()), payloads))
        }
        _ => None,
    }
}

fn find_filter(s: &IrStruct) -> Option<IrFilter> {
    FILTER_FIELDS.iter().find_map(|candidate| {
        let f = s.field(candidate)?;
        match f.rust_type.as_str() {
            "String" => Some(IrFilter {
                field: f.name.clone(),
                optional: false,
            }),
            "Option<String>" => Some(IrFilter {
                field: f.name.clone(),
                optional: true,
            }),
            _ => None,
        }
    })
}
