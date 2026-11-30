//! A parameter of sort `table` (the `table` of a `map`): one row per present value of the
//! type of the kind's one input, each giving a value of the type of its one output.

use std::collections::BTreeMap;

use crate::document::Port;
use crate::node::{Fields, Node};
use crate::types::{Literal, Value};

/// Reads the rows of `node` over the input `from` and the output `to`. A `from` that is not
/// finite, a row value not of its type, a value of `from` with two rows or with none is an
/// error, in that order.
pub(super) fn rows(node: &Node, from: &Port, to: &Port) -> Result<BTreeMap<Value, Value>, String> {
    let Some(count) = from.ty.cardinality() else {
        return Err(format!(
            "a table needs a finite input type, not {}",
            from.ty
        ));
    };
    let items = node
        .as_seq()
        .ok_or_else(|| format!("a table is a list of rows, not {}", node.shape()))?;
    let mut table = BTreeMap::new();
    for (position, item) in items.iter().enumerate() {
        let (input, output) =
            row(item, from, to).map_err(|message| format!("row {position}: {message}"))?;
        if table.insert(input.clone(), output).is_some() {
            return Err(format!("row {position}: a second row for `{input}`"));
        }
    }
    if u64::try_from(table.len()).ok() != Some(count) {
        return Err(format!(
            "a table has one row per value of {}: {count} rows, not {}",
            from.ty,
            table.len()
        ));
    }
    Ok(table)
}

fn row(node: &Node, from: &Port, to: &Port) -> Result<(Value, Value), String> {
    let fields = Fields::of(node, "a table row", &["in", "out"], &["in", "out"])?;
    let input = from
        .ty
        .read_present(&Literal::from_node(fields.require("in")?)?)?;
    let output = to.ty.read(&Literal::from_node(fields.require("out")?)?)?;
    Ok((input, output))
}
