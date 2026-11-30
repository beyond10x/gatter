//! Reading an instance's parameter values against their sorts, and the types and ports they
//! fix.

use std::collections::BTreeMap;

use crate::document::{Parameter, ParameterSort, Port, PortEntry, Ports};
use crate::instance::fsm::Transition;
use crate::name::Name;
use crate::node::{Fields, Node};
use crate::types::{Literal, Type, TypeExpr, Value};

/// A parameter's value, read against its sort.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Held {
    Type(Type),
    Value(Value),
    Ports(Vec<Port>),
    States(Vec<Name>),
    State(Name),
    Word(Name),
    Names(Vec<Name>),
    Count(i64),
    Transitions(Vec<Transition>),
    Table(BTreeMap<Value, Value>),
    /// A parameter of sort `source`, `digest` or `training`, held as written: the rule of its
    /// kind reads it, in its own order of faults (rule `learned`).
    Raw(Node),
}

/// The values read so far, by parameter name.
pub(super) type Resolved = BTreeMap<Name, Held>;

/// The order parameters are read in: those that need no other first, then those that read the
/// parameter their `of` names, then those that read the instance's ports.
#[derive(Clone, Copy)]
pub(super) enum Phase {
    /// Sorts `type`, `ports`, `states`, `word`, `names`, `count`, `source`, `digest` and
    /// `training`.
    Free,
    /// Sorts `value` and `state`.
    Dependent,
    /// Sorts `transitions` and `table`.
    Ported,
}

impl Phase {
    pub(super) fn covers(self, sort: ParameterSort) -> bool {
        match self {
            Phase::Free => matches!(
                sort,
                ParameterSort::Type
                    | ParameterSort::Ports
                    | ParameterSort::States
                    | ParameterSort::Word
                    | ParameterSort::Names
                    | ParameterSort::Count
                    | ParameterSort::Source
                    | ParameterSort::Digest
                    | ParameterSort::Training
            ),
            Phase::Dependent => matches!(sort, ParameterSort::Value | ParameterSort::State),
            Phase::Ported => matches!(sort, ParameterSort::Transitions | ParameterSort::Table),
        }
    }
}

/// Reads one parameter of a sort of the phases `Free` and `Dependent`.
pub(super) fn read(parameter: &Parameter, node: &Node, held: &Resolved) -> Result<Held, String> {
    match parameter.sort {
        ParameterSort::Type => {
            let ty = Type::from_node(node)?;
            match &parameter.one_of {
                Some(forms) if !forms.contains(&ty.form()) => Err(format!(
                    "{ty} is not one of the types this parameter admits"
                )),
                _ => Ok(Held::Type(ty)),
            }
        }
        ParameterSort::Value => {
            let Held::Type(ty) = referenced(parameter, held)? else {
                return Err("`of` names no type parameter".to_owned());
            };
            ty.read(&Literal::from_node(node)?).map(Held::Value)
        }
        ParameterSort::Ports => port_list(node).map(Held::Ports),
        ParameterSort::States => crate::types::enum_names(node).map(Held::States),
        ParameterSort::State => {
            let Held::States(states) = referenced(parameter, held)? else {
                return Err("`of` names no states parameter".to_owned());
            };
            let text = node
                .as_str()
                .ok_or_else(|| "a state is a name".to_owned())?;
            states
                .iter()
                .find(|state| *state == text)
                .cloned()
                .map(Held::State)
                .ok_or_else(|| format!("`{text}` is not one of the states"))
        }
        ParameterSort::Word => {
            let text = node
                .as_str()
                .ok_or_else(|| format!("a word is a name, not {}", node.shape()))?;
            parameter
                .words
                .iter()
                .flatten()
                .find(|word| *word == text)
                .cloned()
                .map(Held::Word)
                .ok_or_else(|| format!("`{text}` is not one of the parameter's words"))
        }
        ParameterSort::Names => names(node, parameter).map(Held::Names),
        ParameterSort::Count => count(node, parameter).map(Held::Count),
        ParameterSort::Source | ParameterSort::Digest | ParameterSort::Training => {
            Ok(Held::Raw(node.clone()))
        }
        ParameterSort::Transitions | ParameterSort::Table => {
            Err("this parameter is read after the ports".to_owned())
        }
    }
}

fn referenced<'a>(parameter: &Parameter, held: &'a Resolved) -> Result<&'a Held, String> {
    parameter
        .of
        .as_ref()
        .and_then(|of| held.get(of))
        .ok_or_else(|| "the parameter that `of` names has no value".to_owned())
}

fn port_list(node: &Node) -> Result<Vec<Port>, String> {
    let items = node.as_seq().ok_or_else(|| "ports are a list".to_owned())?;
    items
        .iter()
        .map(|item| {
            let fields = Fields::of(item, "a port", &["name", "type"], &["name", "type"])?;
            let name = fields
                .require("name")?
                .as_str()
                .ok_or_else(|| "a port's name is a string".to_owned())?;
            Ok(Port {
                name: Name::new(name)?,
                ty: Type::from_node(fields.require("type")?)?,
            })
        })
        .collect()
}

/// A list of at least the parameter's `min` names (1 when it states none) and at most its
/// `max`, no name twice.
fn names(node: &Node, parameter: &Parameter) -> Result<Vec<Name>, String> {
    let items = node
        .as_seq()
        .ok_or_else(|| format!("names are a list, not {}", node.shape()))?;
    let length = i128::try_from(items.len()).unwrap_or(i128::MAX);
    let fewest = parameter.min.unwrap_or(1);
    if length < i128::from(fewest) {
        return Err(format!(
            "the list holds at least {fewest} name{}",
            if fewest == 1 { "" } else { "s" }
        ));
    }
    if let Some(most) = parameter.max
        && length > i128::from(most)
    {
        return Err(format!("the list holds at most {most} names, not {length}"));
    }
    let mut names: Vec<Name> = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| format!("a name is a string, not {}", item.shape()))?;
        let name = Name::new(text)?;
        if names.contains(&name) {
            return Err(format!("the list names `{name}` twice"));
        }
        names.push(name);
    }
    Ok(names)
}

/// An integer from the parameter's `min` to its `max`, both included; a bound the parameter
/// does not state does not bound it.
fn count(node: &Node, parameter: &Parameter) -> Result<i64, String> {
    let Node::Int(value) = node else {
        return Err(format!("a count is an integer, not {}", node.shape()));
    };
    let below = parameter.min.is_some_and(|min| *value < i128::from(min));
    let above = parameter.max.is_some_and(|max| *value > i128::from(max));
    if below || above {
        let bound =
            |bound: Option<i64>| bound.map_or_else(|| "unbounded".to_owned(), |b| b.to_string());
        return Err(format!(
            "{value} is not from {} to {}",
            bound(parameter.min),
            bound(parameter.max)
        ));
    }
    i64::try_from(*value).map_err(|_| format!("{value} is out of range"))
}

/// The type a type expression of the kind stands for.
pub(super) fn type_of(expr: &TypeExpr, held: &Resolved) -> Result<Type, String> {
    match expr {
        TypeExpr::Type(ty) => Ok(ty.clone()),
        TypeExpr::Param(param) => match held.get(param) {
            Some(Held::Type(ty)) => Ok(ty.clone()),
            Some(Held::States(states)) => Ok(Type::Enum(states.clone())),
            _ => Err(format!("the parameter `{param}` holds no type")),
        },
    }
}

/// The ports a kind's port list stands for, in list order.
pub(super) fn ports(ports: &Ports, held: &Resolved) -> Result<Vec<Port>, String> {
    match ports {
        Ports::List(entries) => {
            let mut list = Vec::new();
            for entry in entries {
                list.extend(entry_ports(entry, held)?);
            }
            Ok(list)
        }
        Ports::Param(reference) => match held.get(&reference.param) {
            Some(Held::Ports(list)) => Ok(list.clone()),
            _ => Err(format!(
                "the parameter `{}` holds no ports",
                reference.param
            )),
        },
    }
}

fn entry_ports(entry: &PortEntry, held: &Resolved) -> Result<Vec<Port>, String> {
    match entry {
        PortEntry::Port(port) => Ok(vec![Port {
            name: port.name.clone(),
            ty: type_of(&port.ty, held)?,
        }]),
        PortEntry::Each(each) => {
            let ty = type_of(&each.ty, held)?;
            let names = match held.get(&each.each) {
                Some(Held::Names(names)) => names,
                Some(Held::Type(Type::Enum(variants))) => variants,
                _ => {
                    return Err(format!(
                        "the parameter `{}` holds no names and no enum",
                        each.each
                    ));
                }
            };
            Ok(names
                .iter()
                .map(|name| Port {
                    name: name.clone(),
                    ty: ty.clone(),
                })
                .collect())
        }
        PortEntry::Fields(fields) => match held.get(&fields.fields) {
            Some(Held::Type(Type::Record(record))) => Ok(record
                .iter()
                .map(|field| Port {
                    name: field.name.clone(),
                    ty: field.ty.clone(),
                })
                .collect()),
            _ => Err(format!(
                "the parameter `{}` holds no record type",
                fields.fields
            )),
        },
    }
}

/// The value of the first parameter that holds one of this shape.
pub(super) fn find<'a, T>(held: &'a Resolved, pick: impl Fn(&'a Held) -> Option<T>) -> Option<T> {
    held.values().find_map(pick)
}
