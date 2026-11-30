//! The IO-free kernel of gatter (design § 2, G1): reading a `gatter/1` document, `check`,
//! `step`, the scenario runner and the KPIs of a composite. Every function is a function of its
//! arguments: no file, socket, clock, environment, process or thread is touched here, and the
//! boundary test in `tests/` holds that.
//!
//! The order of use: [`read`] a document, [`check`] its composite into a [`Circuit`], then
//! [`step`] it tick by tick or [`run_scenarios`] over it; [`kpi_document`] derives and measures
//! its KPIs side by side.

mod catalog;
mod check;
mod constants;
mod document;
mod instance;
mod kpi;
mod learned;
mod name;
mod node;
mod number;
mod path;
mod plain;
mod predicate;
mod refusal;
mod scenario;
mod state;
mod step;
mod types;

pub use catalog::{Behaviour, Catalog, Kind, KindRef};
pub use check::{
    BoundProperty, Circuit, PlacedInstance, Probe, Sizes, check, check_counted, check_document,
    check_sections, check_with,
};
pub use constants::{
    EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT, FLATTEN_LIMIT, IMPLICATION_LIMIT, KPI_VALUE_LIMIT,
    SEARCH_LIMIT,
};
pub use document::{
    AbsentPolicy, Assignment, CheckExpect, CheckSection, ComponentKind, Composite,
    CompositeDocument, CompositeScenario, CompositeTick, Connection, Constant, Contract, Document,
    Edit, ExpectedPropertyFailure, ExpectedRefusal, ExpectedScenarioFailure, ExploreExpect,
    ExploreSection, FORMAT, Field, FindingKind, FrontMember, GeneticExpect, GeneticParameters,
    GeneticSection, Instance, KindScenario, KindSignature, KindTick, KpiBetter, KpiCompose,
    KpiDeclaration, KpiExpect, KpiFinding, KpiReading, KpiSection, KpiValues, Measure, Meta,
    MutationPoint, MuxBranch, Obligation, OnlyFor, Opaque, Outcome, ParamRef, Parameter,
    ParameterSort, PointKind, Port, PortEach, PortEntry, PortFields, Ports, Property,
    PropertyResult, PropertyVerdict, RefusalEntry, Rule, SearchExpect, SearchMode, SearchResultRow,
    SearchSection, Shape, Term, TypeConstructor, Verdict, Word, WordSet, read,
};
pub use instance::{Fsm, StateSpec, Transition, Unit};
pub use kpi::{
    BoundMeasure, Kpi, bind_measures, declared_kpis, derive_kpis, kpi_document, kpi_document_with,
    kpi_report, measure_kpis, require_ticks,
};
pub use learned::{
    Brain, EvaluationError, Learned, Lifter, Loss, NoCheckpoints, Recording, TARGET_NAME, Training,
    Untrained, lift, record,
};
pub use name::Name;
pub use node::{Decimal, Node};
pub use number::Number;
pub use path::{Path, TraceKey};
pub use predicate::{BoundPredicate, Predicate};
pub use refusal::{Command, Refusal, RefusalWord};
pub use scenario::{
    ExpectedState, RunError, Scenario, ScenarioFailure, ScenarioTick, kind_circuits, run,
    run_scenario, run_scenarios, run_with,
};
pub use state::State;
pub use step::{Evaluation, Fault, evaluate, step};
pub use types::{
    Dtype, Literal, RecordField, TENSOR_DIM_LIMIT, TENSOR_RANK_LIMIT, Tensor, TensorType, Type,
    TypeExpr, TypeForm, Value,
};
