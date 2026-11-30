//! What each behaviour needs to evaluate an instance, fixed by its parameters and ports, and
//! its state at tick 0.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::catalog::Behaviour;
use crate::document::{Opaque, Port};
use crate::instance::fsm::Fsm;
use crate::instance::learn::{self, Form};
use crate::instance::params::{self, Held, Resolved};
use crate::instance::tree;
use crate::learned::LearnedMachine;
use crate::name::Name;
use crate::types::{Type, Value};

/// How a unit is evaluated, with what its parameters fix.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Machine {
    And,
    Or,
    Not,
    Xor,
    /// The variants of `sel`'s enum; input `1 + i` is variant `i`'s.
    Mux(Vec<Name>),
    Compare(Comparison),
    Map(BTreeMap<Value, Value>),
    /// The fields of the output's record type, in field order.
    Pack(Vec<Name>),
    /// The fields of the input's record type, in field order.
    Unpack(Vec<Name>),
    Merge,
    Register,
    Counter {
        lo: i64,
        hi: i64,
    },
    Timer {
        n: i64,
    },
    /// An `fsm`, its table shared by every instance `check` resolves with the same parameters.
    Fsm(Rc<Fsm>),
    /// A behaviour-tree atom compiled to an fsm (rule `behaviour-tree`), its states numbered:
    /// the state `i`, an `int`, is the fsm's `s<i>`; an atom without state is always in `s0`.
    /// The table is shared like an `fsm`'s.
    Compiled(Rc<Fsm>),
    /// An opaque kind (rule `oracle`): its outputs are those of the outcome its answer names.
    /// The table is shared like an `fsm`'s.
    Opaque(Rc<Oracle>),
    /// `encode`: the variants of its input's enum in declared order, and its form.
    Encode(Vec<Name>, Form),
    /// `decode`: the variants of its output's enum in declared order, and its form.
    Decode(Vec<Name>, Form),
    /// `learned`: its node, and its brain once lifted (rule `lifting`).
    Learned(LearnedMachine),
}

/// The outcomes of an opaque kind: their names in declared order and, per outcome, the value
/// of every output in port order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Oracle {
    pub(crate) names: Vec<Name>,
    pub(crate) outputs: Vec<Vec<Value>>,
}

/// A `compare`: its operator, and for an enum the variants in declared order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Comparison {
    pub(crate) op: Op,
    pub(crate) order: Vec<Name>,
}

/// The operators of `compare`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Op {
    fn of(word: &str) -> Option<Self> {
        Some(match word {
            "eq" => Op::Eq,
            "ne" => Op::Ne,
            "lt" => Op::Lt,
            "le" => Op::Le,
            "gt" => Op::Gt,
            "ge" => Op::Ge,
            _ => return None,
        })
    }
}

/// The machine of `behaviour` over the resolved parameters and ports, and the initial state of
/// a kind with state of type `state`; an error says what the parameters get wrong.
pub(super) fn build(
    behaviour: Behaviour,
    held: &Resolved,
    inputs: &[Port],
    outputs: &[Port],
    state: Option<&Type>,
    opaque: Option<&Opaque>,
) -> Result<(Machine, Value), String> {
    let first_type = |ports: &[Port]| ports.first().map(|port| port.ty.clone());
    let machine = match behaviour {
        Behaviour::And => Machine::And,
        Behaviour::Or => Machine::Or,
        Behaviour::Not => Machine::Not,
        Behaviour::Xor => Machine::Xor,
        Behaviour::Merge => Machine::Merge,
        Behaviour::Register => Machine::Register,
        Behaviour::Mux => match first_type(inputs) {
            Some(Type::Enum(variants)) => Machine::Mux(variants),
            _ => return Err("`sel` is of an enum type".to_owned()),
        },
        Behaviour::Compare => {
            let op = params::find(held, |value| match value {
                Held::Word(word) => Op::of(word.as_str()),
                _ => None,
            })
            .ok_or_else(|| "the operator is one of eq, ne, lt, le, gt, ge".to_owned())?;
            let order = match first_type(inputs) {
                Some(Type::Enum(variants)) => variants,
                _ => Vec::new(),
            };
            Machine::Compare(Comparison { op, order })
        }
        Behaviour::Map => Machine::Map(
            params::find(held, |value| match value {
                Held::Table(rows) => Some(rows.clone()),
                _ => None,
            })
            .unwrap_or_default(),
        ),
        Behaviour::Pack => Machine::Pack(field_names(first_type(outputs))),
        Behaviour::Unpack => Machine::Unpack(field_names(first_type(inputs))),
        Behaviour::Counter => match state {
            Some(Type::Int { lo, hi }) => Machine::Counter { lo: *lo, hi: *hi },
            _ => return Err("a counter's type is an int".to_owned()),
        },
        Behaviour::Timer => match state {
            Some(Type::Int { lo: 0, hi }) if *hi >= 1 => Machine::Timer { n: *hi },
            _ => return Err("a timer's type is {int: [0, n]} with n at least 1".to_owned()),
        },
        Behaviour::Fsm => Machine::Fsm(Rc::new(Fsm {
            states: params::find(held, |value| match value {
                Held::States(states) => Some(states.clone()),
                _ => None,
            })
            .unwrap_or_default(),
            transitions: params::find(held, |value| match value {
                Held::Transitions(transitions) => Some(transitions.clone()),
                _ => None,
            })
            .unwrap_or_default(),
        })),
        Behaviour::Sequence => Machine::Compiled(Rc::new(tree::sequence(inputs.len())?)),
        Behaviour::Fallback => Machine::Compiled(Rc::new(tree::fallback(inputs.len())?)),
        Behaviour::Parallel => Machine::Compiled(Rc::new(tree::parallel(
            inputs.len(),
            count(held, "k").ok_or_else(|| "a parallel states its `k`".to_owned())?,
        )?)),
        Behaviour::Decorator => match held.get("mode") {
            Some(Held::Word(mode)) => {
                Machine::Compiled(Rc::new(tree::decorator(mode.as_str(), count(held, "n"))?))
            }
            _ => return Err("a decorator states its `mode`".to_owned()),
        },
        Behaviour::Condition => Machine::Compiled(Rc::new(tree::condition()?)),
        Behaviour::Action => Machine::Compiled(Rc::new(tree::action()?)),
        Behaviour::Opaque => Machine::Opaque(Rc::new(oracle(
            opaque.ok_or_else(|| "an opaque kind declares its outcomes".to_owned())?,
            outputs,
        )?)),
        Behaviour::Encode => {
            let variants = enum_variants(first_type(inputs))?;
            let form = learn::form(&first_type(outputs).unwrap_or(Type::Bool), variants.len())
                .map_err(|detail| format!("`to`: {detail}"))?;
            Machine::Encode(variants, form)
        }
        Behaviour::Decode => {
            let variants = enum_variants(first_type(outputs))?;
            let form = learn::form(&first_type(inputs).unwrap_or(Type::Bool), variants.len())
                .map_err(|detail| format!("`from`: {detail}"))?;
            Machine::Decode(variants, form)
        }
        Behaviour::Learned => Machine::Learned(learn::learned(held, inputs, outputs)?),
    };
    let initial = match &machine {
        Machine::Counter { lo, .. } => Value::Int(*lo),
        Machine::Timer { .. } | Machine::Compiled(_) => Value::Int(0),
        _ => params::find(held, |value| match value {
            Held::Value(value) => Some(value.clone()),
            Held::State(state) => Some(Value::Variant(state.clone())),
            _ => None,
        })
        .unwrap_or(Value::Absent),
    };
    Ok((machine, initial))
}

/// The value of the parameter `name` of sort `count`.
fn count(held: &Resolved, name: &str) -> Option<i64> {
    match held.get(name) {
        Some(Held::Count(value)) => Some(*value),
        _ => None,
    }
}

/// The fields of a record type, in field order; none for another type.
fn enum_variants(ty: Option<Type>) -> Result<Vec<Name>, String> {
    match ty {
        Some(Type::Enum(variants)) => Ok(variants),
        _ => Err("an enum is converted, of an `enum` type".to_owned()),
    }
}

fn field_names(ty: Option<Type>) -> Vec<Name> {
    ty.map(|ty| ty.fields().iter().map(|field| field.name.clone()).collect())
        .unwrap_or_default()
}

/// The outcomes of `opaque` read against the output ports: per outcome a present value of
/// every output, in port order.
fn oracle(opaque: &Opaque, outputs: &[Port]) -> Result<Oracle, String> {
    let values = opaque
        .outcomes
        .iter()
        .map(|outcome| {
            outputs
                .iter()
                .map(|port| {
                    let literal = outcome.out.get(&port.name).ok_or_else(|| {
                        format!(
                            "the outcome `{}` gives the output `{}` no value",
                            outcome.name, port.name
                        )
                    })?;
                    port.ty
                        .read_present(literal)
                        .map_err(|detail| format!("the outcome `{}`: {detail}", outcome.name))
                })
                .collect::<Result<Vec<Value>, String>>()
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Oracle {
        names: opaque
            .outcomes
            .iter()
            .map(|outcome| outcome.name.clone())
            .collect(),
        outputs: values,
    })
}
