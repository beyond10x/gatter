//! `spec/meta/documents.yaml`: a key written as `null` counts as written. Where the key is
//! refused, `null` is refused at that key; where a value is required, `null` is
//! `MalformedDocument` at that key. So `null` is never read as a key left out.
//!
//! The class is checked whole, driven by the shapes of `spec/meta/documents.yaml`: every key of
//! every shape that a `gatter/1` file of `spec/` writes, and every entry of a `map<name, ...>`
//! whose values have a shape, is written once as `null` in one document that the reader
//! otherwise admits, and the reader must refuse that document at exactly that key.
//!
//! The same walk drives the leaves `integer` and `boolean` (shape `number`): a quoted value is
//! never one of them, and neither is a scalar of another leaf.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use gatter_core::{
    Catalog, Decimal, Document, Meta, Node, RefusalWord, RunError, Shape, read, run,
};

use crate::support::{spec_dir, spec_document, spec_text};

/// The shapes of `spec/meta/documents.yaml`.
fn shapes() -> Vec<Shape> {
    match spec_document("meta/documents.yaml") {
        Document::Meta(meta) => {
            let Meta { shapes, .. } = *meta;
            shapes
        }
        other => panic!("documents.yaml is no meta document: {other:?}"),
    }
}

/// A place in a document where a key is written: its path as a refusal names it, the place
/// in the tree, and what it is an instance of (a shape's field, or an entry of a map field).
struct Site {
    at: String,
    steps: Vec<Step>,
    class: String,
    /// The shape the value of the key has.
    of: String,
    /// For a key inside the value of an atom's parameter whose sort is a shape (`training`):
    /// the reader takes the value whole, and `check` refuses a fault as `InvalidParameter` at
    /// this instance path.
    check_at: Option<String>,
}

#[derive(Clone)]
enum Step {
    Key(usize),
    Item(usize),
}

struct Walk<'a> {
    shapes: &'a [Shape],
    sites: Vec<Site>,
    /// The kind of a kind document, whose scenarios give its parameters.
    kind: Option<String>,
    /// The name of the composite whose keys are being walked.
    holder: String,
    /// Inside the value of a parameter: where `check` refuses it.
    check_at: Option<String>,
}

impl Walk<'_> {
    fn shape(&self, name: &str) -> Option<&Shape> {
        self.shapes
            .iter()
            .find(|shape| shape.name == name && !shape.fields.is_empty())
    }

    /// Walks `node`, which a document writes where `of` is expected.
    fn node(&mut self, node: &Node, of: &str, at: &str, steps: &[Step], class: &str) {
        if let Some(item) = of.strip_prefix("list<").and_then(|of| of.strip_suffix('>')) {
            for (index, child) in node.as_seq().unwrap_or_default().iter().enumerate() {
                let mut steps = steps.to_vec();
                steps.push(Step::Item(index));
                self.node(child, item, &format!("{at}[{index}]"), &steps, class);
            }
            return;
        }
        if let Some(inner) = of.strip_prefix("map<").and_then(|of| of.strip_suffix('>')) {
            let (_, value) = inner.split_once(", ").expect("map<key, value>");
            if value == "any" {
                return;
            }
            for (index, (key, child)) in node.as_map().unwrap_or_default().iter().enumerate() {
                let mut steps = steps.to_vec();
                steps.push(Step::Key(index));
                let at = format!("{at}.{key}");
                let class = format!("{class} entry");
                self.sites.push(Site {
                    at: at.clone(),
                    steps: steps.clone(),
                    class: class.clone(),
                    of: value.to_owned(),
                    check_at: self.check_at.clone(),
                });
                self.node(child, value, &at, &steps, &class);
            }
            return;
        }
        let Some(shape) = self.shape(of) else {
            return;
        };
        let fields: Vec<(String, String)> = shape
            .fields
            .iter()
            .map(|field| (field.name.to_string(), field.of.clone()))
            .collect();
        let shape_name = shape.name.to_string();
        let name = entry(node, "name")
            .and_then(Node::as_str)
            .map(str::to_owned);
        match shape_name.as_str() {
            "composite" => self.holder = name.clone().unwrap_or_default(),
            "kind" => self.kind.clone_from(&name),
            _ => {}
        }
        // Where `check` refuses a parameter of this instance or kind scenario, and its kind.
        let parameters = match shape_name.as_str() {
            "instance" => entry(node, "kind").and_then(Node::as_str).map(|kind| {
                (
                    kind.to_owned(),
                    format!("{}/{}", self.holder, name.unwrap_or_default()),
                )
            }),
            "kind-scenario" => self.kind.clone().map(|kind| (kind, format!("{at}.params"))),
            _ => None,
        };
        for (index, (key, child)) in node.as_map().unwrap_or_default().iter().enumerate() {
            let Some((_, of)) = fields.iter().find(|(name, _)| name == key) else {
                continue;
            };
            let mut steps = steps.to_vec();
            steps.push(Step::Key(index));
            let at = if at.is_empty() {
                key.clone()
            } else {
                format!("{at}.{key}")
            };
            let class = format!("{shape_name}.{key}");
            self.sites.push(Site {
                at: at.clone(),
                steps: steps.clone(),
                class: class.clone(),
                of: of.clone(),
                check_at: self.check_at.clone(),
            });
            self.node(child, of, &at, &steps, &class);
            if let (Some((kind, check_at)), "params") = (&parameters, key.as_str()) {
                self.parameters(child, kind, check_at, &at, &steps);
            }
        }
    }

    /// Walks each parameter of `params`, of an instance of the atom `kind`, whose sort is a
    /// shape: the reader takes such a value whole, and `check` reads it.
    fn parameters(&mut self, params: &Node, kind: &str, check_at: &str, at: &str, steps: &[Step]) {
        let catalog = Catalog::atoms();
        let Some(kind) = catalog.get(kind) else {
            return;
        };
        for (index, (key, child)) in params.as_map().unwrap_or_default().iter().enumerate() {
            let Some(parameter) = kind
                .signature
                .parameters
                .iter()
                .find(|parameter| parameter.name == key.as_str())
            else {
                continue;
            };
            let sort = serde_json::to_value(parameter.sort).expect("a sort");
            let Some(sort) = sort.as_str().filter(|sort| self.shape(sort).is_some()) else {
                continue;
            };
            let mut steps = steps.to_vec();
            steps.push(Step::Key(index));
            self.check_at = Some(check_at.to_owned());
            self.node(child, sort, &format!("{at}.{key}"), &steps, sort);
            self.check_at = None;
        }
    }
}

/// The value of `key` in the mapping `node`.
fn entry<'a>(node: &'a Node, key: &str) -> Option<&'a Node> {
    node.as_map()?
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// `node` with the value at `steps` replaced by `with`.
fn replaced(node: &Node, steps: &[Step], with: &Node) -> Node {
    let Some((first, rest)) = steps.split_first() else {
        return with.clone();
    };
    match (node, first) {
        (Node::Map(entries), Step::Key(at)) => Node::Map(
            entries
                .iter()
                .enumerate()
                .map(|(index, (key, value))| {
                    let value = if index == *at {
                        replaced(value, rest, with)
                    } else {
                        value.clone()
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        (Node::Seq(items), Step::Item(at)) => Node::Seq(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    if index == *at {
                        replaced(item, rest, with)
                    } else {
                        item.clone()
                    }
                })
                .collect(),
        ),
        _ => panic!("a step that does not fit the tree"),
    }
}

/// `node` written as JSON, which YAML 1.2 reads as the same tree.
fn json(node: &Node, out: &mut String) {
    match node {
        Node::Null => out.push_str("null"),
        Node::Bool(value) => write!(out, "{value}").expect("a string takes it"),
        Node::Int(value) => write!(out, "{value}").expect("a string takes it"),
        // A plain decimal: its binary64 spelled with a point or an exponent, so that it reads
        // back as a decimal and not as an integer.
        Node::Float(value) => {
            let value = value.get();
            if value.is_nan() {
                out.push_str(".nan");
            } else if value.is_infinite() {
                out.push_str(if value > 0.0 { ".inf" } else { "-.inf" });
            } else {
                write!(out, "{value:?}").expect("a string takes it");
            }
        }
        Node::Str(text) => out.push_str(&serde_json::to_string(text).expect("a string")),
        Node::Seq(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                json(item, out);
            }
            out.push(']');
        }
        Node::Map(entries) => {
            out.push('{');
            for (index, (key, value)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(&serde_json::to_string(key).expect("a string"));
                out.push_str(": ");
                json(value, out);
            }
            out.push('}');
        }
    }
}

/// `text` as a tree, read as the reader reads YAML: only `true` and `false` are booleans.
fn tree_of(text: &str) -> Node {
    let mut options = serde_saphyr::Options::default();
    options.strict_booleans = true;
    serde_saphyr::from_str_with_options(text, options).expect("YAML")
}

fn text_of(node: &Node) -> String {
    let mut out = String::new();
    json(node, &mut out);
    out
}

/// The `gatter/1` files of `spec/` in path order, without the ESS part.
fn gatter_files() -> Vec<String> {
    let mut found = Vec::new();
    for dir in ["atoms", "examples", "meta", "refusals"] {
        let entries = std::fs::read_dir(spec_dir().join(dir)).expect("a spec directory");
        for entry in entries {
            let name = entry.expect("an entry").file_name();
            let name = name.to_string_lossy();
            if name.ends_with(".yaml") {
                found.push(format!("{dir}/{name}"));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_key_written_as_null_is_refused_at_that_key() {
    let shapes = shapes();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut faults: Vec<String> = Vec::new();
    for path in gatter_files() {
        let text = spec_text(&path);
        let Ok(document) = read(&text) else {
            continue;
        };
        let tree = tree_of(&text);
        assert!(
            read(&text_of(&tree)).is_ok_and(|again| again == document),
            "spec/{path} written as JSON reads otherwise"
        );
        let mut walk = Walk {
            shapes: &shapes,
            sites: Vec::new(),
            kind: None,
            holder: String::new(),
            check_at: None,
        };
        walk.node(&tree, "document", "", &[], "");
        for site in walk.sites {
            if !seen.insert(site.class.clone()) {
                continue;
            }
            let word = if site.at == "format" {
                RefusalWord::UnsupportedFormat
            } else {
                RefusalWord::MalformedDocument
            };
            match read(&text_of(&replaced(&tree, &site.steps, &Node::Null))) {
                Ok(_) => faults.push(format!(
                    "spec/{path}: `{}: null` ({}) is admitted",
                    site.at, site.class
                )),
                Err(refusal)
                    if refusal.word == word
                        && refusal.at == site.at
                        && (word == RefusalWord::UnsupportedFormat
                            || refusal.detail.contains("null")) => {}
                Err(refusal) => faults.push(format!(
                    "spec/{path}: `{}: null` ({}) is refused as {refusal}",
                    site.at, site.class
                )),
            }
        }
    }
    assert!(
        seen.len() > 100,
        "the walk reached only {} keys: {seen:?}",
        seen.len()
    );
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The value of `node` at `steps`.
fn value_at<'a>(node: &'a Node, steps: &[Step]) -> &'a Node {
    let Some((first, rest)) = steps.split_first() else {
        return node;
    };
    let child = match (node, first) {
        (Node::Map(entries), Step::Key(at)) => entries.get(*at).map(|(_, value)| value),
        (Node::Seq(items), Step::Item(at)) => items.get(*at),
        _ => None,
    };
    value_at(child.expect("a step that fits the tree"), rest)
}

/// A key of shape `integer` is read in a term (`mux-branch.weight`), which is read whole and
/// refused at the key of its `structure` (shape `term`), so the walk does not reach it.
const READ_IN_A_TERM: &[&str] = &["mux-branch.weight"];

/// Shape `number`: a quoted value is never an integer or a boolean, and neither is a scalar of
/// another leaf. Every key of shape `integer` or `boolean` that a `gatter/1` file of `spec/`
/// writes is written once quoted with its own spelling and once as another plain scalar (for
/// an integer a decimal and `true`, for a boolean `1`), in a document the reader otherwise
/// admits, and the reader must refuse it as `MalformedDocument` at exactly that key. A key
/// inside the value of an atom's parameter (shape `training`) is read by `check`, not by the
/// reader: there the reader admits the document and `run` refuses it as `InvalidParameter` at
/// the instance. The walk
/// must reach every such key the shapes declare.
#[test]
fn every_integer_and_boolean_key_refuses_a_quoted_or_other_scalar() {
    let shapes = shapes();
    let declared: BTreeSet<String> = shapes
        .iter()
        .flat_map(|shape| {
            shape
                .fields
                .iter()
                .filter(|field| field.of == "integer" || field.of == "boolean")
                .map(move |field| format!("{}.{}", shape.name, field.name))
        })
        .filter(|class| !READ_IN_A_TERM.contains(&class.as_str()))
        .collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut faults: Vec<String> = Vec::new();
    for path in gatter_files() {
        let text = spec_text(&path);
        if read(&text).is_err() {
            continue;
        }
        let tree = tree_of(&text);
        let mut walk = Walk {
            shapes: &shapes,
            sites: Vec::new(),
            kind: None,
            holder: String::new(),
            check_at: None,
        };
        walk.node(&tree, "document", "", &[], "");
        for site in walk.sites {
            let others = match site.of.as_str() {
                "integer" => vec![Node::Float(Decimal::new(0.5)), Node::Bool(true)],
                "boolean" => vec![Node::Int(1)],
                _ => continue,
            };
            if !seen.insert(site.class.clone()) {
                continue;
            }
            let spelling = match value_at(&tree, &site.steps) {
                Node::Int(value) => value.to_string(),
                Node::Bool(value) => value.to_string(),
                other => {
                    faults.push(format!(
                        "spec/{path}: `{}` ({}) holds {other:?}, no plain {}",
                        site.at, site.class, site.of
                    ));
                    continue;
                }
            };
            for with in std::iter::once(Node::Str(spelling)).chain(others) {
                let written = text_of(&with);
                let changed = read(&text_of(&replaced(&tree, &site.steps, &with)));
                if let Some(check_at) = &site.check_at {
                    match changed.map(|document| run(&document, &Catalog::atoms())) {
                        Ok(Err(RunError::Refused(refusal)))
                            if refusal.word == RefusalWord::InvalidParameter
                                && refusal.at == *check_at => {}
                        other => faults.push(format!(
                            "spec/{path}: `{}: {written}` ({}) gives {other:?}, not \
                             InvalidParameter at {check_at}",
                            site.at, site.class
                        )),
                    }
                    continue;
                }
                match changed {
                    Ok(_) => faults.push(format!(
                        "spec/{path}: `{}: {written}` ({}) is admitted",
                        site.at, site.class
                    )),
                    Err(refusal)
                        if refusal.word == RefusalWord::MalformedDocument
                            && refusal.at == site.at => {}
                    Err(refusal) => faults.push(format!(
                        "spec/{path}: `{}: {written}` ({}) is refused as {refusal}",
                        site.at, site.class
                    )),
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    let missed: Vec<&String> = declared.difference(&seen).collect();
    assert!(
        missed.is_empty(),
        "no file of spec/ writes these keys of shape integer or boolean, so the walk does not \
         drive them: {missed:?}"
    );
}
