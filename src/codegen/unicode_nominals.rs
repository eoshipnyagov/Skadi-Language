//! Nominal identity stays in the frontend; storage fits the declared value domain.
use super::unicode_lowering::Type;
use crate::ast_nodes::{Program, Statement};

pub(super) struct Nominal {
    pub name: String,
    pub variants: Vec<(String, i64)>,
}
pub(super) fn collect(program: &Program) -> Vec<Nominal> {
    program
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::LabelDecl { name, variants, .. } => Some(Nominal {
                name: name.clone(),
                variants: variants
                    .iter()
                    .map(|variant| (variant.name.clone(), variant.discriminant))
                    .collect(),
            }),
            Statement::TagDecl { name, variants, .. } => Some(Nominal {
                name: name.clone(),
                variants: variants
                    .iter()
                    .enumerate()
                    .map(|(index, name)| (name.clone(), index as i64))
                    .collect(),
            }),
            _ => None,
        })
        .collect()
}
pub(super) fn literal(value: i64) -> String {
    if value == i64::MIN {
        "INT64_MIN".into()
    } else if value < 0 {
        format!("(-INT64_C({}))", -value)
    } else {
        format!("INT64_C({value})")
    }
}
pub(super) fn declarations(nominals: &[Nominal]) -> String {
    nominals
        .iter()
        .enumerate()
        .map(|(id, nominal)| {
            let minimum = nominal
                .variants
                .iter()
                .map(|(_, value)| *value)
                .min()
                .unwrap_or(0);
            let maximum = nominal
                .variants
                .iter()
                .map(|(_, value)| *value)
                .max()
                .unwrap_or(0);
            let c = if minimum >= i8::MIN as i64 && maximum <= i8::MAX as i64 {
                "int8_t"
            } else if minimum >= i16::MIN as i64 && maximum <= i16::MAX as i64 {
                "int16_t"
            } else if minimum >= i32::MIN as i64 && maximum <= i32::MAX as i64 {
                "int32_t"
            } else {
                "int64_t"
            };
            format!("typedef {c} {};\n", Type::Nominal(id).c())
        })
        .collect()
}
