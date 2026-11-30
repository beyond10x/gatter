//! The IO-free kernel of gatter (design § 2, G1): reading a `gatter/1` document, `check`,
//! `step` and the scenario runner. Every function is a function of its arguments: no file,
//! socket, clock, environment, process or thread is touched here, and the boundary test in
//! `tests/` holds that.
//!
//! The order of use: [`read`] a document, [`check`] its composite into a [`Circuit`], then
//! [`step`] it tick by tick or [`run_scenarios`] over it.

mod catalog;
mod check;
mod constants;
mod document;
mod instance;
mod name;
mod node;
mod path;
mod predicate;
mod refusal;
mod scenario;
mod state;
mod step;
mod types;

pub use catalog::{Behaviour, Catalog, Kind, KindRef, OracleSignatures, Oracles};
pub use check::{
    BoundProperty, Circuit, PlacedInstance, Probe, Sizes, check, check_counted, check_document,
    check_sections, check_with,
};
pub use constants::{
    EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT, FLATTEN_LIMIT, IMPLICATION_LIMIT, SEARCH_LIMIT,
};
pub use document::{
    AbsentPolicy, Assignment, CheckExpect, CheckSection, ComponentKind, Composite,
    CompositeDocument, CompositeScenario, CompositeTick, Connection, Constant, Contract, Document,
    Edit, ExpectedPropertyFailure, ExpectedRefusal, ExpectedScenarioFailure, ExploreExpect,
    ExploreSection, FORMAT, Field, Instance, KindScenario, KindSignature, KindTick, Meta,
    MutationPoint, Obligation, OnlyFor, Opaque, Outcome, ParamRef, Parameter, ParameterSort,
    PointKind, Port, PortEach, PortEntry, PortFields, Ports, Property, PropertyResult,
    PropertyVerdict, RefusalEntry, Rule, SearchExpect, SearchMode, SearchResultRow, SearchSection,
    Shape, TypeConstructor, Verdict, Word, WordSet, read,
};
pub use instance::{Fsm, StateSpec, Transition, Unit};
pub use name::Name;
pub use node::Node;
pub use path::{Path, TraceKey};
pub use predicate::{BoundPredicate, Predicate};
pub use refusal::{Command, Refusal, RefusalWord};
pub use scenario::{
    ExpectedState, RunError, Scenario, ScenarioFailure, ScenarioTick, kind_circuits, run,
    run_scenario, run_scenarios,
};
pub use state::State;
pub use step::{Evaluation, evaluate, step};
pub use types::{Literal, RecordField, Type, TypeExpr, TypeForm, Value};
