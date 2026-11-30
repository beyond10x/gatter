//! The declarations of the atoms of `spec/atoms/`, as the kernel holds them; the conformance
//! tests compare each with its file.

use std::collections::BTreeMap;

use crate::catalog::{Behaviour, Kind};
use crate::document::{
    AbsentPolicy, Contract, KindSignature, OnlyFor, Opaque, Outcome, ParamRef, Parameter,
    ParameterSort, Port, PortEach, PortEntry, PortFields, Ports,
};
use crate::name::Name;
use crate::types::{Literal, Type, TypeExpr, TypeForm};

/// Every atom, then the opaque kinds, in the order of rule `read`.
pub(super) fn all() -> Vec<Kind> {
    vec![
        gate("and", Behaviour::And, &["a", "b"]),
        gate("or", Behaviour::Or, &["a", "b"]),
        gate("not", Behaviour::Not, &["a"]),
        gate("xor", Behaviour::Xor, &["a", "b"]),
        mux(),
        compare(),
        map(),
        pack(),
        unpack(),
        merge(),
        register(),
        counter(),
        timer(),
        fsm(),
        walk("sequence", Behaviour::Sequence),
        walk("fallback", Behaviour::Fallback),
        parallel(),
        decorator(),
        condition(),
        action(),
        encode(),
        decode(),
        learned(),
        harness_node(),
        llm_node(),
    ]
}

fn name(text: &'static str) -> Name {
    Name::kernel(text)
}

fn param(param: &'static str) -> TypeExpr {
    TypeExpr::Param(name(param))
}

fn port(port: &'static str, ty: TypeExpr) -> PortEntry {
    PortEntry::Port(Port {
        name: name(port),
        ty,
    })
}

fn type_parameter(parameter: &'static str, one_of: Option<&[TypeForm]>) -> Parameter {
    Parameter {
        name: name(parameter),
        sort: ParameterSort::Type,
        one_of: one_of.map(<[TypeForm]>::to_vec),
        of: None,
        words: None,
        min: None,
        max: None,
        only_for: None,
    }
}

fn parameter(parameter: &'static str, sort: ParameterSort, of: Option<&'static str>) -> Parameter {
    Parameter {
        name: name(parameter),
        sort,
        one_of: None,
        of: of.map(name),
        words: None,
        min: None,
        max: None,
        only_for: None,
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

fn kind(
    kind: &'static str,
    behaviour: Behaviour,
    parameters: Vec<Parameter>,
    inputs: Vec<PortEntry>,
    outputs: Vec<PortEntry>,
    contract: Contract,
    absent: AbsentPolicy,
) -> Kind {
    Kind {
        signature: KindSignature {
            name: name(kind),
            parameters,
            inputs: Ports::List(inputs),
            outputs: Ports::List(outputs),
            contract,
            absent,
            opaque: None,
        },
        behaviour,
    }
}

fn gate(gate: &'static str, behaviour: Behaviour, inputs: &[&'static str]) -> Kind {
    kind(
        gate,
        behaviour,
        vec![type_parameter("t", Some(&[TypeForm::Bool, TypeForm::Tri]))],
        inputs.iter().map(|input| port(input, param("t"))).collect(),
        vec![port("z", param("t"))],
        contract(0, None),
        AbsentPolicy::Strict,
    )
}

fn mux() -> Kind {
    kind(
        "mux",
        Behaviour::Mux,
        vec![
            type_parameter("cases", Some(&[TypeForm::Enum])),
            type_parameter("t", None),
        ],
        vec![
            port("sel", param("cases")),
            PortEntry::Each(PortEach {
                each: name("cases"),
                ty: param("t"),
            }),
        ],
        vec![port("z", param("t"))],
        contract(0, None),
        AbsentPolicy::Value,
    )
}

fn compare() -> Kind {
    let op = Parameter {
        words: Some(
            ["eq", "ne", "lt", "le", "gt", "ge"]
                .into_iter()
                .map(name)
                .collect(),
        ),
        ..parameter("op", ParameterSort::Word, None)
    };
    kind(
        "compare",
        Behaviour::Compare,
        vec![
            type_parameter("t", Some(&[TypeForm::Int, TypeForm::Enum])),
            op,
        ],
        vec![port("a", param("t")), port("b", param("t"))],
        vec![port("z", TypeExpr::Type(Type::Bool))],
        contract(0, None),
        AbsentPolicy::Strict,
    )
}

fn map() -> Kind {
    let finite = [
        TypeForm::Bool,
        TypeForm::Tri,
        TypeForm::Int,
        TypeForm::Enum,
        TypeForm::Bits,
        TypeForm::Record,
        TypeForm::Option,
    ];
    kind(
        "map",
        Behaviour::Map,
        vec![
            type_parameter("from", Some(&finite)),
            type_parameter("to", None),
            parameter("table", ParameterSort::Table, None),
        ],
        vec![port("a", param("from"))],
        vec![port("z", param("to"))],
        contract(0, None),
        AbsentPolicy::Strict,
    )
}

fn pack() -> Kind {
    kind(
        "pack",
        Behaviour::Pack,
        vec![type_parameter("t", Some(&[TypeForm::Record]))],
        vec![PortEntry::Fields(PortFields { fields: name("t") })],
        vec![port("z", param("t"))],
        contract(0, None),
        AbsentPolicy::Strict,
    )
}

fn unpack() -> Kind {
    kind(
        "unpack",
        Behaviour::Unpack,
        vec![type_parameter("t", Some(&[TypeForm::Record]))],
        vec![port("a", param("t"))],
        vec![PortEntry::Fields(PortFields { fields: name("t") })],
        contract(0, None),
        AbsentPolicy::Strict,
    )
}

fn merge() -> Kind {
    kind(
        "merge",
        Behaviour::Merge,
        vec![
            type_parameter("t", None),
            parameter("priority", ParameterSort::Names, None),
        ],
        vec![PortEntry::Each(PortEach {
            each: name("priority"),
            ty: param("t"),
        })],
        vec![port("z", param("t"))],
        contract(0, None),
        AbsentPolicy::Value,
    )
}

fn register() -> Kind {
    kind(
        "register",
        Behaviour::Register,
        vec![
            type_parameter("t", None),
            parameter("init", ParameterSort::Value, Some("t")),
        ],
        vec![port("d", param("t"))],
        vec![port("q", param("t"))],
        contract(1, Some(param("t"))),
        AbsentPolicy::Value,
    )
}

fn counter() -> Kind {
    kind(
        "counter",
        Behaviour::Counter,
        vec![type_parameter("t", Some(&[TypeForm::Int]))],
        vec![
            port("inc", TypeExpr::Type(Type::Bool)),
            port("reset", TypeExpr::Type(Type::Bool)),
        ],
        vec![port("q", param("t"))],
        contract(1, Some(param("t"))),
        AbsentPolicy::Value,
    )
}

fn timer() -> Kind {
    kind(
        "timer",
        Behaviour::Timer,
        vec![type_parameter("t", Some(&[TypeForm::Int]))],
        vec![port("start", TypeExpr::Type(Type::Bool))],
        vec![port("due", TypeExpr::Type(Type::Bool))],
        contract(1, Some(param("t"))),
        AbsentPolicy::Value,
    )
}

fn fsm() -> Kind {
    let from_param = |param: &'static str| Ports::Param(ParamRef { param: name(param) });
    Kind {
        signature: KindSignature {
            name: name("fsm"),
            parameters: vec![
                parameter("inputs", ParameterSort::Ports, None),
                parameter("outputs", ParameterSort::Ports, None),
                parameter("states", ParameterSort::States, None),
                parameter("initial", ParameterSort::State, Some("states")),
                parameter("transitions", ParameterSort::Transitions, None),
            ],
            inputs: from_param("inputs"),
            outputs: from_param("outputs"),
            contract: contract(0, Some(param("states"))),
            absent: AbsentPolicy::Value,
            opaque: None,
        },
        behaviour: Behaviour::Fsm,
    }
}

/// The status of a behaviour-tree node (rule `status`): a plain enum, in this order.
fn status() -> Type {
    Type::Enum(STATUS.into_iter().map(name).collect())
}

/// The variants of the status, in order.
pub(crate) const STATUS: [&str; 3] = ["success", "failure", "running"];

fn status_port(port: &'static str) -> PortEntry {
    self::port(port, TypeExpr::Type(status()))
}

fn bool_port(port: &'static str) -> PortEntry {
    self::port(port, TypeExpr::Type(Type::Bool))
}

/// A parameter of sort `count` from `min` to `max`.
fn count(parameter: &'static str, min: i64, max: i64) -> Parameter {
    Parameter {
        min: Some(min),
        max: Some(max),
        ..self::parameter(parameter, ParameterSort::Count, None)
    }
}

/// The parameter `children`: 1 to 8 names, one input of a status each.
fn children() -> (Parameter, PortEntry) {
    let children = Parameter {
        min: Some(1),
        max: Some(8),
        ..parameter("children", ParameterSort::Names, None)
    };
    let inputs = PortEntry::Each(PortEach {
        each: name("children"),
        ty: TypeExpr::Type(status()),
    });
    (children, inputs)
}

/// A behaviour-tree node: latency 0, `absent` as a value, the one output `status`.
fn node(
    node: &'static str,
    behaviour: Behaviour,
    parameters: Vec<Parameter>,
    inputs: Vec<PortEntry>,
    state: Option<TypeExpr>,
) -> Kind {
    kind(
        node,
        behaviour,
        parameters,
        inputs,
        vec![status_port("status")],
        contract(0, state),
        AbsentPolicy::Value,
    )
}

/// `sequence` and `fallback`: the same parameter and ports.
fn walk(walk: &'static str, behaviour: Behaviour) -> Kind {
    let (children, inputs) = children();
    node(walk, behaviour, vec![children], vec![inputs], None)
}

fn parallel() -> Kind {
    let (children, inputs) = children();
    node(
        "parallel",
        Behaviour::Parallel,
        vec![children, count("k", 1, 8)],
        vec![inputs],
        None,
    )
}

fn decorator() -> Kind {
    let mode = Parameter {
        words: Some(
            ["invert", "retry", "timeout"]
                .into_iter()
                .map(name)
                .collect(),
        ),
        ..parameter("mode", ParameterSort::Word, None)
    };
    let n = Parameter {
        only_for: Some(OnlyFor {
            param: name("mode"),
            words: vec![name("retry"), name("timeout")],
        }),
        ..count("n", 1, 1024)
    };
    node(
        "decorator",
        Behaviour::Decorator,
        vec![mode, n],
        vec![status_port("child")],
        Some(TypeExpr::Type(Type::Int { lo: 0, hi: 1024 })),
    )
}

fn condition() -> Kind {
    node(
        "condition",
        Behaviour::Condition,
        Vec::new(),
        vec![bool_port("holds")],
        None,
    )
}

fn action() -> Kind {
    node(
        "action",
        Behaviour::Action,
        Vec::new(),
        vec![bool_port("done"), bool_port("failed")],
        None,
    )
}

/// `encode` and `decode`: a type parameter `from` and `to` of the constructors given, the
/// input `a` of `from`, the output `z` of `to`; latency 0, strict in `absent`.
fn convert(convert: &'static str, behaviour: Behaviour, from: TypeForm, to: TypeForm) -> Kind {
    kind(
        convert,
        behaviour,
        vec![
            type_parameter("from", Some(&[from])),
            type_parameter("to", Some(&[to])),
        ],
        vec![port("a", param("from"))],
        vec![port("z", param("to"))],
        contract(0, None),
        AbsentPolicy::Strict,
    )
}

fn encode() -> Kind {
    convert(
        "encode",
        Behaviour::Encode,
        TypeForm::Enum,
        TypeForm::Tensor,
    )
}

fn decode() -> Kind {
    convert(
        "decode",
        Behaviour::Decode,
        TypeForm::Tensor,
        TypeForm::Enum,
    )
}

fn learned() -> Kind {
    let from_param = |param: &'static str| Ports::Param(ParamRef { param: name(param) });
    Kind {
        signature: KindSignature {
            name: name("learned"),
            parameters: vec![
                parameter("inputs", ParameterSort::Ports, None),
                parameter("outputs", ParameterSort::Ports, None),
                parameter("model", ParameterSort::Source, None),
                parameter("weights", ParameterSort::Digest, None),
                parameter("train", ParameterSort::Training, None),
            ],
            inputs: from_param("inputs"),
            outputs: from_param("outputs"),
            contract: contract(0, None),
            absent: AbsentPolicy::Value,
            opaque: None,
        },
        behaviour: Behaviour::Learned,
    }
}

fn enum_of(variants: &[&'static str]) -> Type {
    Type::Enum(variants.iter().copied().map(name).collect())
}

/// An opaque kind (rule `opaque`): ports of fixed types, one output `outcome`, and per outcome
/// the value of that output, the outcome's own name.
fn opaque(kind: &'static str, inputs: Vec<PortEntry>, outcomes: &[&'static str]) -> Kind {
    let outcome = |outcome: &&'static str| Outcome {
        name: name(outcome),
        out: BTreeMap::from([(name("outcome"), Literal::Word((*outcome).to_owned()))]),
    };
    Kind {
        signature: KindSignature {
            name: name(kind),
            parameters: Vec::new(),
            inputs: Ports::List(inputs),
            outputs: Ports::List(vec![port("outcome", TypeExpr::Type(enum_of(outcomes)))]),
            contract: contract(0, None),
            absent: AbsentPolicy::Value,
            opaque: Some(Opaque {
                outcomes: outcomes.iter().map(outcome).collect(),
            }),
        },
        behaviour: Behaviour::Opaque,
    }
}

/// A real agent harness run by the host; its account may be a subscription (rule `account`).
fn harness_node() -> Kind {
    opaque(
        "harness_node",
        vec![
            port(
                "route",
                TypeExpr::Type(enum_of(&["pass_through", "translate"])),
            ),
            port(
                "account",
                TypeExpr::Type(enum_of(&["api_key", "keyless", "subscription"])),
            ),
        ],
        &["completed", "budget", "killed", "error", "steer-halt"],
    )
}

/// One direct model call made by the host; its account is never a subscription (rule
/// `account`).
fn llm_node() -> Kind {
    opaque(
        "llm_node",
        vec![port(
            "account",
            TypeExpr::Type(enum_of(&["api_key", "keyless"])),
        )],
        &["answer", "tool_call", "refusal", "error"],
    )
}
