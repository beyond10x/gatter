//! The kinds the kernel knows: in the slice the five atoms of `spec/atoms/` (rule `read`).

use crate::document::{
    AbsentPolicy, Contract, KindSignature, ParamRef, Parameter, ParameterSort, Port, Ports,
};
use crate::name::Name;
use crate::types::{TypeExpr, TypeForm};

/// How the kernel evaluates a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Behaviour {
    /// Conjunction of `a` and `b`, Kleene's strong rule over `tri`.
    And,
    /// Disjunction of `a` and `b`, Kleene's strong rule over `tri`.
    Or,
    /// Negation of `a`, keeping `unknown`.
    Not,
    /// A one-tick delay: the output is the state, the next state is the input.
    Register,
    /// A Mealy machine over the parameters `states`, `initial` and `transitions`.
    Fsm,
}

/// A kind the kernel can check and step: its signature and its behaviour.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    /// Name, parameters, ports, contract and absent policy.
    pub signature: KindSignature,
    /// How it is evaluated.
    pub behaviour: Behaviour,
}

/// The kinds an instance may name.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalog {
    kinds: Vec<Kind>,
}

impl Catalog {
    /// The five atoms of the slice: `and`, `or`, `not`, `register`, `fsm`.
    pub fn atoms() -> Self {
        Self {
            kinds: vec![
                gate("and", Behaviour::And, &["a", "b"]),
                gate("or", Behaviour::Or, &["a", "b"]),
                gate("not", Behaviour::Not, &["a"]),
                register(),
                fsm(),
            ],
        }
    }

    /// The kind named `name`.
    pub fn get(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|kind| kind.signature.name == name)
    }

    /// Every kind, in the order they were added.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// Adds `kind`, replacing a kind of the same name.
    pub fn insert(&mut self, kind: Kind) {
        match self
            .kinds
            .iter_mut()
            .find(|known| known.signature.name == kind.signature.name)
        {
            Some(known) => *known = kind,
            None => self.kinds.push(kind),
        }
    }
}

impl Default for Catalog {
    fn default() -> Self {
        Self::atoms()
    }
}

fn name(text: &'static str) -> Name {
    Name::kernel(text)
}

fn param_port(port: &'static str, param: &'static str) -> Port<TypeExpr> {
    Port {
        name: name(port),
        ty: TypeExpr::Param(name(param)),
    }
}

fn parameter(
    parameter: &'static str,
    sort: ParameterSort,
    one_of: Option<Vec<TypeForm>>,
    of: Option<&'static str>,
) -> Parameter {
    Parameter {
        name: name(parameter),
        sort,
        one_of,
        of: of.map(name),
    }
}

fn contract(latency: u32, state: Option<TypeExpr>) -> Contract {
    Contract {
        latency,
        state,
        assume: Vec::new(),
        guarantee: Vec::new(),
    }
}

fn gate(kind: &'static str, behaviour: Behaviour, inputs: &[&'static str]) -> Kind {
    Kind {
        signature: KindSignature {
            name: name(kind),
            parameters: vec![parameter(
                "t",
                ParameterSort::Type,
                Some(vec![TypeForm::Bool, TypeForm::Tri]),
                None,
            )],
            inputs: Ports::List(inputs.iter().map(|input| param_port(input, "t")).collect()),
            outputs: Ports::List(vec![param_port("z", "t")]),
            contract: contract(0, None),
            absent: AbsentPolicy::Strict,
        },
        behaviour,
    }
}

fn register() -> Kind {
    Kind {
        signature: KindSignature {
            name: name("register"),
            parameters: vec![
                parameter("t", ParameterSort::Type, None, None),
                parameter("init", ParameterSort::Value, None, Some("t")),
            ],
            inputs: Ports::List(vec![param_port("d", "t")]),
            outputs: Ports::List(vec![param_port("q", "t")]),
            contract: contract(1, Some(TypeExpr::Param(name("t")))),
            absent: AbsentPolicy::Value,
        },
        behaviour: Behaviour::Register,
    }
}

fn fsm() -> Kind {
    let from_param = |param: &'static str| Ports::Param(ParamRef { param: name(param) });
    Kind {
        signature: KindSignature {
            name: name("fsm"),
            parameters: vec![
                parameter("inputs", ParameterSort::Ports, None, None),
                parameter("outputs", ParameterSort::Ports, None, None),
                parameter("states", ParameterSort::States, None, None),
                parameter("initial", ParameterSort::State, None, Some("states")),
                parameter("transitions", ParameterSort::Transitions, None, None),
            ],
            inputs: from_param("inputs"),
            outputs: from_param("outputs"),
            contract: contract(0, Some(TypeExpr::Param(name("states")))),
            absent: AbsentPolicy::Value,
        },
        behaviour: Behaviour::Fsm,
    }
}
