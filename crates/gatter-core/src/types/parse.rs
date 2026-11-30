//! Reading a type as a document writes it (`spec/meta/types.yaml`, field `form`).

use crate::name::Name;
use crate::node::{Fields, Node};
use crate::types::{RecordField, TensorType, Type};

const FORMS: &str = "bool, tri, text, bytes, {int: [lo, hi]}, {enum: [...]}, {bits: n}, \
                     {record: [...]}, {option: T}, {list: [T, max]} or {tensor: [dtype, [dim, ...]]}";

/// The type `node` writes.
pub(super) fn type_of(node: &Node) -> Result<Type, String> {
    if let Some(name) = node.as_str() {
        return match name {
            "bool" => Ok(Type::Bool),
            "tri" => Ok(Type::Tri),
            "text" => Ok(Type::Text),
            "bytes" => Ok(Type::Bytes),
            other => Err(format!("`{other}` is no type; a type is {FORMS}")),
        };
    }
    match node.single_entry() {
        Some(("int", bounds)) => int(bounds),
        Some(("enum", names)) => enum_names(names).map(Type::Enum),
        Some(("bits", width)) => bits(width),
        Some(("record", fields)) => record(fields),
        Some(("option", held)) => option(held),
        Some(("list", list)) => list_of(list),
        Some(("tensor", tensor)) => TensorType::from_node(tensor).map(Type::Tensor),
        _ => Err(format!("a type is {FORMS}, not {}", node.shape())),
    }
}

fn int(node: &Node) -> Result<Type, String> {
    let bound = |node: &Node| match node {
        Node::Int(value) => {
            i64::try_from(*value).map_err(|_| format!("{value} is outside -2^63 to 2^63 - 1"))
        }
        other => Err(format!("an int bound is an integer, not {}", other.shape())),
    };
    match node.as_seq() {
        Some([lo, hi]) => {
            let (lo, hi) = (bound(lo)?, bound(hi)?);
            if lo <= hi {
                Ok(Type::Int { lo, hi })
            } else {
                Err(format!("an int range has lo <= hi, not {lo} > {hi}"))
            }
        }
        _ => Err("an int is {int: [<lo>, <hi>]}".to_owned()),
    }
}

/// Enum variants: at least one name, none twice, none `absent`.
pub(crate) fn enum_names(node: &Node) -> Result<Vec<Name>, String> {
    let items = node
        .as_seq()
        .ok_or_else(|| "an enum lists its names".to_owned())?;
    if items.is_empty() {
        return Err("an enum has at least one name".to_owned());
    }
    let mut names: Vec<Name> = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| format!("an enum name is a string, not {}", item.shape()))?;
        let name = Name::new(text)?;
        if name == "absent" {
            return Err("an enum variant is never named `absent`".to_owned());
        }
        if names.contains(&name) {
            return Err(format!("the enum names `{name}` twice"));
        }
        names.push(name);
    }
    Ok(names)
}

fn bits(node: &Node) -> Result<Type, String> {
    match node {
        Node::Int(width @ 1..=64) => u8::try_from(*width)
            .map(Type::Bits)
            .map_err(|_| "a bits width is from 1 to 64".to_owned()),
        _ => Err("a bits width is an integer from 1 to 64".to_owned()),
    }
}

fn record(node: &Node) -> Result<Type, String> {
    let items = node
        .as_seq()
        .ok_or_else(|| "a record lists its fields".to_owned())?;
    if items.is_empty() {
        return Err("a record has at least one field".to_owned());
    }
    let mut fields: Vec<RecordField> = Vec::with_capacity(items.len());
    for item in items {
        let entry = Fields::of(item, "a record field", &["name", "type"], &["name", "type"])?;
        let name = entry
            .require("name")?
            .as_str()
            .ok_or_else(|| "a record field's name is a string".to_owned())?;
        let name = Name::new(name)?;
        if fields.iter().any(|field| field.name == name) {
            return Err(format!("the record names the field `{name}` twice"));
        }
        let ty = type_of(entry.require("type")?)?;
        fields.push(RecordField { name, ty });
    }
    Ok(Type::Record(fields))
}

fn option(node: &Node) -> Result<Type, String> {
    let held = type_of(node)?;
    match &held {
        Type::Option(_) => Err("an option holds no option".to_owned()),
        Type::Enum(names) if names.iter().any(|name| *name == "none") => {
            Err("an option holds no enum with a variant `none`".to_owned())
        }
        _ => Ok(Type::Option(Box::new(held))),
    }
}

fn list_of(node: &Node) -> Result<Type, String> {
    match node.as_seq() {
        Some([element, Node::Int(max)]) if *max >= 1 => {
            let max = u64::try_from(*max).map_err(|_| format!("{max} is too large a max"))?;
            Ok(Type::List(Box::new(type_of(element)?), max))
        }
        _ => Err("a list is {list: [<type>, <max>]}, max an integer of at least 1".to_owned()),
    }
}
