//! The present values of a finite type, in the order of `spec/meta/types.yaml` (field
//! `values`), and how many there are.

use crate::types::{Type, Value};

impl Type {
    /// The number of present values of a finite type, saturating at `u64::MAX`; `None` for a
    /// type that is not finite. Nothing is enumerated.
    pub fn cardinality(&self) -> Option<u64> {
        match self {
            Type::Bool => Some(2),
            Type::Tri => Some(3),
            Type::Int { lo, hi } => {
                let span = i128::from(*hi) - i128::from(*lo) + 1;
                Some(u64::try_from(span).unwrap_or(u64::MAX))
            }
            Type::Enum(names) => Some(u64::try_from(names.len()).unwrap_or(u64::MAX)),
            Type::Bits(width) => Some(1_u64.checked_shl(u32::from(*width)).unwrap_or(u64::MAX)),
            Type::Record(fields) => fields.iter().try_fold(1_u64, |product, field| {
                field
                    .ty
                    .cardinality()
                    .map(|count| product.saturating_mul(count))
            }),
            Type::Option(held) => held.cardinality().map(|count| count.saturating_add(1)),
            Type::List(..) | Type::Text | Type::Bytes | Type::Tensor(_) => None,
        }
    }

    /// The present values of a finite type with at most `limit` of them, in the order
    /// exploration enumerates them; `None` for a type that is not finite or has more. `absent`
    /// is not among them.
    pub fn values_within(&self, limit: u64) -> Option<Vec<Value>> {
        if self.cardinality()? > limit {
            return None;
        }
        Some(self.enumerate())
    }

    /// Every present value; call only on a finite type of a bounded cardinality.
    fn enumerate(&self) -> Vec<Value> {
        match self {
            Type::Bool => vec![Value::False, Value::True],
            Type::Tri => vec![Value::False, Value::Unknown, Value::True],
            Type::Int { lo, hi } => (*lo..=*hi).map(Value::Int).collect(),
            Type::Enum(names) => names.iter().cloned().map(Value::Variant).collect(),
            Type::Bits(width) => {
                let count = 1_u64.checked_shl(u32::from(*width)).unwrap_or(u64::MAX);
                (0..count)
                    .map(|word| Value::Bits {
                        width: *width,
                        word,
                    })
                    .collect()
            }
            Type::Record(fields) => {
                let mut records: Vec<Vec<(crate::name::Name, Value)>> = vec![Vec::new()];
                for field in fields {
                    let values = field.ty.enumerate();
                    records = records
                        .iter()
                        .flat_map(|prefix| {
                            values.iter().map(move |value| {
                                let mut record = prefix.clone();
                                record.push((field.name.clone(), value.clone()));
                                record
                            })
                        })
                        .collect();
                }
                records.into_iter().map(Value::Record).collect()
            }
            Type::Option(held) => std::iter::once(Value::None)
                .chain(held.enumerate())
                .collect(),
            Type::List(..) | Type::Text | Type::Bytes | Type::Tensor(_) => Vec::new(),
        }
    }
}
