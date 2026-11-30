//! The declarations of the atoms of `spec/atoms/`, as the kernel holds them; the conformance
//! tests compare each with its file.

use crate::catalog::{Behaviour, Kind};
use crate::document::{
    AbsentPolicy, Contract, KindSignature, ParamRef, Parameter, ParameterSort, Port, PortEach,
    PortEntry, PortFields, Ports,
};
use crate::name::Name;
use crate::types::{Type, TypeExpr, TypeForm};

/// Every atom, in the order of rule `read`.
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
    }
}

fn parameter(parameter: &'static str, sort: ParameterSort, of: Option<&'static str>) -> Parameter {
    Parameter {
        name: name(parameter),
        sort,
        one_of: None,
        of: of.map(name),
        words: None,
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
        },
        behaviour: Behaviour::Fsm,
    }
}
