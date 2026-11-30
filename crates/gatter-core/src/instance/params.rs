//! Reading an instance's parameter values against their sorts, and the types and ports they
//! fix.

use std::collections::BTreeMap;

use crate::document::{Parameter, ParameterSort, Port, Ports};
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
    Transitions(Vec<Transition>),
}

/// The values read so far, by parameter name.
pub(super) type Resolved = BTreeMap<Name, Held>;

/// The order parameters are read in: those that need no other first.
#[derive(Clone, Copy)]
pub(super) enum Phase {
    /// Sorts `type`, `ports` and `states`.
    Free,
    /// Sorts `value` and `state`, which read the parameter their `of` names.
    Dependent,
}

impl Phase {
    pub(super) fn covers(self, sort: ParameterSort) -> bool {
        match self {
            Phase::Free => matches!(
                sort,
                ParameterSort::Type | ParameterSort::Ports | ParameterSort::States
            ),
            Phase::Dependent => matches!(sort, ParameterSort::Value | ParameterSort::State),
        }
    }
}

/// Reads one parameter of a sort other than `transitions`.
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
        ParameterSort::States => state_names(node).map(Held::States),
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
        ParameterSort::Transitions => Err("transitions are read after the ports".to_owned()),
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

/// State names follow the rules of enum names: at least one, none twice, none `absent`.
fn state_names(node: &Node) -> Result<Vec<Name>, String> {
    match Type::from_node(&Node::Map(vec![("enum".to_owned(), node.clone())]))? {
        Type::Enum(names) => Ok(names),
        _ => Err("states are a list of names".to_owned()),
    }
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

/// The ports a kind's port list stands for.
pub(super) fn ports(ports: &Ports, held: &Resolved) -> Result<Vec<Port>, String> {
    match ports {
        Ports::List(list) => list
            .iter()
            .map(|port| {
                Ok(Port {
                    name: port.name.clone(),
                    ty: type_of(&port.ty, held)?,
                })
            })
            .collect(),
        Ports::Param(reference) => match held.get(&reference.param) {
            Some(Held::Ports(list)) => Ok(list.clone()),
            _ => Err(format!(
                "the parameter `{}` holds no ports",
                reference.param
            )),
        },
    }
}

/// The states the kind's `states` parameter holds.
pub(super) fn states(held: &Resolved) -> Option<&Vec<Name>> {
    held.values().find_map(|value| match value {
        Held::States(states) => Some(states),
        _ => None,
    })
}

/// The transitions the kind's `transitions` parameter holds.
pub(super) fn transitions(held: &Resolved) -> Option<&Vec<Transition>> {
    held.values().find_map(|value| match value {
        Held::Transitions(transitions) => Some(transitions),
        _ => None,
    })
}

/// The initial state: the value of the first parameter of sort `value` or `state`; `absent`
/// when there is none.
pub(super) fn initial_state(parameters: &[Parameter], held: &Resolved) -> Value {
    parameters
        .iter()
        .find_map(|parameter| match held.get(&parameter.name) {
            Some(Held::Value(value)) => Some(value.clone()),
            Some(Held::State(state)) => Some(Value::Variant(state.clone())),
            _ => None,
        })
        .unwrap_or(Value::Absent)
}
