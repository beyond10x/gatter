//! Reading a literal as a value of a type (`spec/meta/documents.yaml`, shape `value`), and a
//! value that crosses a connection read as a value of the `to` type (rule `rule-1`).

use crate::types::{Dtype, Literal, Tensor, TensorType, Type, Value};

const ABSENT: &str = "absent";

impl Type {
    /// Reads a literal as a value of this type; `absent` is a value of every type.
    pub fn read(&self, literal: &Literal) -> Result<Value, String> {
        match literal {
            Literal::Word(word) if word == ABSENT => Ok(Value::Absent),
            _ => self.read_present(literal),
        }
    }

    /// Reads a literal as a present value of this type: `absent` is refused, since it is never
    /// inside another value.
    pub(crate) fn read_present(&self, literal: &Literal) -> Result<Value, String> {
        if matches!(literal, Literal::Word(word) if word == ABSENT) {
            return Err(format!(
                "`absent` is never inside another value; {self} needs a present value here"
            ));
        }
        let no_value = || format!("`{literal}` is no value of {self}");
        match (self, literal) {
            (Type::Bool | Type::Tri, Literal::Bool(value)) => Ok(Value::from(*value)),
            (Type::Tri, Literal::Word(word)) if word == "unknown" => Ok(Value::Unknown),
            (Type::Int { lo, hi }, Literal::Int(value)) => i64::try_from(*value)
                .ok()
                .filter(|value| lo <= value && value <= hi)
                .map(Value::Int)
                .ok_or_else(no_value),
            (Type::Enum(names), Literal::Word(word)) => names
                .iter()
                .find(|name| *name == word.as_str())
                .cloned()
                .map(Value::Variant)
                .ok_or_else(no_value),
            (Type::Bits(width), Literal::Word(word)) => bits(*width, word).ok_or_else(no_value),
            (Type::Option(_), Literal::Word(word)) if word == "none" => Ok(Value::None),
            (Type::Option(held), _) => held.read_present(literal),
            (Type::Record(fields), Literal::Record(entries)) => {
                if let Some((key, _)) = entries
                    .iter()
                    .find(|(key, _)| !fields.iter().any(|field| field.name == key.as_str()))
                {
                    return Err(format!("{self} has no field `{key}`"));
                }
                fields
                    .iter()
                    .map(|field| {
                        let (_, value) = entries
                            .iter()
                            .find(|(key, _)| field.name == key.as_str())
                            .ok_or_else(|| format!("the field `{}` has no value", field.name))?;
                        Ok((field.name.clone(), field.ty.read_present(value)?))
                    })
                    .collect::<Result<_, String>>()
                    .map(Value::Record)
            }
            (Type::List(element, max), Literal::List(items)) => {
                if u64::try_from(items.len()).map_or(true, |len| len > *max) {
                    return Err(format!("{self} holds at most {max} elements"));
                }
                items
                    .iter()
                    .map(|item| element.read_present(item))
                    .collect::<Result<_, String>>()
                    .map(Value::List)
            }
            (Type::Tensor(tensor), Literal::List(_)) => read_tensor(tensor, literal),
            (Type::Text | Type::Bytes, _) => Err(format!(
                "a {self} value other than `absent` has no spelling in v0.1"
            )),
            _ => Err(no_value()),
        }
    }

    /// Whether `value` is a value of this type; `absent` is a value of every type and of no
    /// type inside a record, option or list.
    pub fn admits(&self, value: &Value) -> bool {
        *value == Value::Absent || self.admits_present(value)
    }

    fn admits_present(&self, value: &Value) -> bool {
        match (self, value) {
            (Type::Bool | Type::Tri, Value::False | Value::True) => true,
            (Type::Tri, Value::Unknown) => true,
            (Type::Int { lo, hi }, Value::Int(value)) => lo <= value && value <= hi,
            (Type::Enum(names), Value::Variant(name)) => names.contains(name),
            (Type::Bits(width), Value::Bits { width: own, word }) => {
                width == own && (*width >= 64 || *word < (1_u64 << *width))
            }
            (Type::Option(_), Value::None) => true,
            (Type::Tensor(ty), Value::Tensor(tensor)) => tensor.ty() == *ty,
            (Type::Option(held), _) => held.admits_present(value),
            (Type::Record(fields), Value::Record(entries)) => {
                fields.len() == entries.len()
                    && fields.iter().zip(entries).all(|(field, (name, value))| {
                        field.name == *name && field.ty.admits_present(value)
                    })
            }
            (Type::List(element, max), Value::List(items)) => {
                u64::try_from(items.len()).is_ok_and(|len| len <= *max)
                    && items.iter().all(|item| element.admits_present(item))
            }
            _ => false,
        }
    }

    /// Whether a value of type `from` that crosses a connection into this type changes on the
    /// way: only a record does, which keeps the fields this type has and reads `none` for each
    /// option field it lacks (rule `rule-1`).
    pub(crate) fn reshapes(&self, from: &Type) -> bool {
        self != from && self.holds_record()
    }

    fn holds_record(&self) -> bool {
        match self {
            Type::Record(_) => true,
            Type::Option(held) | Type::List(held, _) => held.holds_record(),
            _ => false,
        }
    }

    /// `value` read as a value of this type (rule `rule-1`): a record keeps only the fields of
    /// this type and reads `none` for every option field it lacks, at every depth; every other
    /// value is unchanged.
    pub(crate) fn reshape(&self, value: &Value) -> Value {
        match (self, value) {
            (Type::Record(fields), Value::Record(entries)) => Value::Record(
                fields
                    .iter()
                    .map(|field| {
                        let held = entries
                            .iter()
                            .find(|(name, _)| *name == field.name)
                            .map_or(Value::None, |(_, value)| field.ty.reshape(value));
                        (field.name.clone(), held)
                    })
                    .collect(),
            ),
            (Type::Option(held), Value::Record(_) | Value::List(_)) => held.reshape(value),
            (Type::List(element, _), Value::List(items)) => {
                Value::List(items.iter().map(|item| element.reshape(item)).collect())
            }
            _ => value.clone(),
        }
    }
}

/// A word of exactly `width` characters `0` and `1`.
fn bits(width: u8, word: &str) -> Option<Value> {
    if word.len() != usize::from(width) || !word.bytes().all(|b| b == b'0' || b == b'1') {
        return None;
    }
    u64::from_str_radix(word, 2)
        .ok()
        .map(|word| Value::Bits { width, word })
}

/// A tensor value (`spec/meta/types.yaml`, type `tensor`): a sequence nested once per
/// dimension, each of that dimension's length, the innermost holding plain numbers. An `f32`
/// element is a YAML integer or decimal that is finite as the nearest `f32`; an `i32` element
/// a YAML integer of 32 bits. A quoted number, a boolean, `.nan` and `.inf` are no element.
fn read_tensor(ty: &TensorType, literal: &Literal) -> Result<Value, String> {
    let mut f32s = Vec::new();
    let mut i32s = Vec::new();
    flatten(ty, &ty.dims, literal, &mut f32s, &mut i32s)?;
    let tensor = match ty.dtype {
        Dtype::F32 => Tensor::f32(ty.dims.clone(), &f32s),
        Dtype::I32 => Tensor::i32(ty.dims.clone(), i32s),
    };
    tensor
        .map(Value::Tensor)
        .ok_or_else(|| format!("`{literal}` is no value of {}", Type::Tensor(ty.clone())))
}

/// Appends the elements of `literal`, a value of the dimensions `dims` of `ty`, in row-major
/// order.
fn flatten(
    ty: &TensorType,
    dims: &[u32],
    literal: &Literal,
    f32s: &mut Vec<f32>,
    i32s: &mut Vec<i32>,
) -> Result<(), String> {
    let whole = || Type::Tensor(ty.clone());
    let Some((dim, inner)) = dims.split_first() else {
        return element(ty.dtype, literal, f32s, i32s)
            .map_err(|detail| format!("{detail}, as an element of {}", whole()));
    };
    let Literal::List(items) = literal else {
        return Err(format!(
            "`{literal}` is no value of {}: a sequence of {dim} is expected there",
            whole()
        ));
    };
    if usize::try_from(*dim).ok() != Some(items.len()) {
        return Err(format!(
            "`{literal}` is no value of {}: a sequence of {dim}, not of {}",
            whole(),
            items.len()
        ));
    }
    items
        .iter()
        .try_for_each(|item| flatten(ty, inner, item, f32s, i32s))
}

fn element(
    dtype: Dtype,
    literal: &Literal,
    f32s: &mut Vec<f32>,
    i32s: &mut Vec<i32>,
) -> Result<(), String> {
    match (dtype, literal) {
        (Dtype::F32, Literal::Int(value)) => {
            // Rounds to the nearest binary32, as the type's values state.
            let narrow = *value as f32;
            if !narrow.is_finite() {
                return Err(format!("`{value}` is not finite as an f32"));
            }
            f32s.push(narrow);
            Ok(())
        }
        (Dtype::F32, Literal::Float(value)) => {
            // Rounds to the nearest binary32, as the type's values state.
            let narrow = value.get() as f32;
            if !narrow.is_finite() {
                return Err(format!("`{value}` is not finite as an f32"));
            }
            f32s.push(narrow);
            Ok(())
        }
        (Dtype::I32, Literal::Int(value)) => {
            let value =
                i32::try_from(*value).map_err(|_| format!("`{value}` does not fit an i32"))?;
            i32s.push(value);
            Ok(())
        }
        _ => Err(format!("`{literal}` is no {dtype} number")),
    }
}
