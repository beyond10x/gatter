//! The scenario runner reports the first failing tick: scenario, tick, port, expected and actual.

use gatter_core::{
    Catalog, CompositeDocument, Document, Literal, Name, RunError, ScenarioFailure, Value, check,
    kind_circuits, run, run_scenarios,
};

use crate::support::{failed, spec_composite, spec_document};

fn confirm() -> CompositeDocument {
    spec_composite("examples/confirm.yaml")
}

fn name(text: &str) -> Name {
    Name::new(text).expect("a name")
}

fn word(text: &str) -> Literal {
    Literal::Word(text.to_owned())
}

fn failure(document: &CompositeDocument) -> ScenarioFailure {
    let circuit = check(&document.composite).expect("confirm is admitted");
    failed(run_scenarios(&circuit)).expect_err("the changed scenario must fail")
}

#[test]
fn a_changed_output_is_reported_at_its_tick_and_port() {
    let mut document = confirm();
    let tick = &mut document.composite.scenarios[1].ticks[1];
    tick.outputs.insert(name("mode"), word("idle"));
    assert_eq!(
        failure(&document),
        ScenarioFailure {
            name: name("request-then-ack-fires"),
            tick: 1,
            port: "mode".to_owned(),
            expected: Value::Variant(name("idle")),
            actual: Value::Variant(name("fired")),
        }
    );
}

#[test]
fn a_changed_state_is_reported_as_instance_state() {
    let mut document = confirm();
    let next = document.composite.scenarios[2].ticks[0]
        .next
        .as_mut()
        .expect("states");
    next.insert(name("held").into(), Literal::Bool(false));
    assert_eq!(
        failure(&document),
        ScenarioFailure {
            name: name("dropped-request-disarms"),
            tick: 0,
            port: "held.state".to_owned(),
            expected: Value::False,
            actual: Value::True,
        }
    );
}

#[test]
fn outputs_are_compared_before_states_and_in_declared_order() {
    let mut document = confirm();
    let tick = &mut document.composite.scenarios[0].ticks[1];
    tick.outputs.insert(name("fire"), Literal::Bool(true));
    tick.outputs.insert(name("mode"), word("armed"));
    tick.next
        .as_mut()
        .expect("states")
        .insert(name("ctl").into(), word("fired"));
    let found = failure(&document);
    assert_eq!((found.tick, found.port.as_str()), (1, "mode"));
}

#[test]
fn a_kind_scenario_reports_its_state_as_state() {
    let Document::Kind(mut kind) = spec_document("atoms/register.yaml") else {
        panic!("register.yaml declares a kind");
    };
    kind.scenarios[0].ticks[2].next = Some(Literal::Bool(true));
    let circuits = kind_circuits(&kind, &Catalog::atoms()).expect("admitted");
    let found = failed(run_scenarios(&circuits[0])).expect_err("the changed state must fail");
    assert_eq!(
        found,
        ScenarioFailure {
            name: name("delays-by-one-tick"),
            tick: 2,
            port: "state".to_owned(),
            expected: Value::True,
            actual: Value::False,
        }
    );
}

#[test]
fn run_counts_every_scenario_of_a_document() {
    let catalog = Catalog::atoms();
    let example = Document::Composite(Box::new(confirm()));
    assert_eq!(run(&example, &catalog), Ok(3));
    assert_eq!(run(&spec_document("atoms/fsm.yaml"), &catalog), Ok(3));
    let refused = Document::Composite(Box::new(spec_composite("refusals/fan-in.yaml")));
    assert!(matches!(run(&refused, &catalog), Err(RunError::Refused(_))));
}
