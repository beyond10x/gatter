//! Measured values (rule `kpi-measure`): a predicate evaluated at every tick of every scenario
//! of the top composite, in declared order, as a property's invariant is.

use crate::check::{Circuit, Probe};
use crate::document::{Measure, malformed};
use crate::kpi::Kpi;
use crate::predicate::BoundPredicate;
use crate::refusal::{Refusal, RefusalWord};
use crate::scenario::{RunError, run_observed};
use crate::state::State;
use crate::step::Evaluation;

/// A `measure` bound to a circuit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundMeasure {
    share: bool,
    predicate: BoundPredicate<Probe>,
}

impl BoundMeasure {
    fn holds(&self, evaluation: &Evaluation, start: &State) -> bool {
        let read = |probe: &Probe| match *probe {
            Probe::Signal(signal) => evaluation.signal(signal),
            Probe::State(slot) => start.get(slot),
        };
        self.predicate.holds(&read)
    }
}

/// Step 1 of rule `kpi`: each KPI's `measure`, in KPI order, bound to `circuit` like a
/// property's invariant; a reference that names nothing or a value not of its type is
/// `MalformedDocument` at `composite.kpis[i].measure`. `None` for a KPI with no `measure`.
pub fn bind_measures(
    circuit: &Circuit,
    kpis: &[Kpi],
) -> Result<Vec<Option<BoundMeasure>>, Refusal> {
    kpis.iter()
        .enumerate()
        .map(|(index, kpi)| {
            kpi.measure
                .as_ref()
                .map(|measure| {
                    circuit
                        .bind_predicate(measure.predicate())
                        .map(|predicate| BoundMeasure {
                            share: matches!(measure, Measure::Share(_)),
                            predicate,
                        })
                        .map_err(|detail| {
                            malformed(format!("composite.kpis[{index}].measure"), detail)
                        })
                })
                .transpose()
        })
        .collect()
}

/// Step 3 of rule `kpi`: a `share` over scenarios with no tick is `InvalidKpi` at the
/// composite.
pub fn require_ticks(circuit: &Circuit, kpis: &[Kpi]) -> Result<(), Refusal> {
    let ticks: usize = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.ticks.len())
        .sum();
    match kpis
        .iter()
        .find(|kpi| matches!(kpi.measure, Some(Measure::Share(_))))
    {
        Some(kpi) if ticks == 0 => Err(Refusal::new(
            RefusalWord::InvalidKpi,
            circuit.name().as_str(),
            format!(
                "KPI `{}`: a share over the scenarios, which have no tick",
                kpi.name
            ),
        )),
        _ => Ok(()),
    }
}

/// Runs the scenarios of `circuit` in declared order and gives per measure its value over
/// every tick: `count` the ticks at which its predicate holds, `share` that count divided by
/// the number of ticks (`None` with no tick). The first failing scenario ends the run: a trace
/// that is not the one the document states measures nothing ([`RunError::Failed`]), and neither
/// does a tick a learned node could not be evaluated at ([`RunError::Broken`]).
pub fn measure_kpis(
    circuit: &Circuit,
    measures: &[Option<BoundMeasure>],
) -> Result<Vec<Option<f64>>, RunError> {
    let mut counts = vec![0_u64; measures.len()];
    let mut ticks: u64 = 0;
    for scenario in circuit.scenarios() {
        run_observed(circuit, scenario, &mut |evaluation, start| {
            ticks += 1;
            for (count, measure) in counts.iter_mut().zip(measures) {
                if measure
                    .as_ref()
                    .is_some_and(|measure| measure.holds(evaluation, start))
                {
                    *count += 1;
                }
            }
        })?;
    }
    // Exact: the ticks of a document's scenarios number far below 2^53.
    let ticks = ticks as f64;
    Ok(measures
        .iter()
        .zip(counts)
        .map(|(measure, count)| {
            let measure = measure.as_ref()?;
            let count = count as f64;
            match (measure.share, ticks > 0.0) {
                (false, _) => Some(count),
                (true, true) => Some(count / ticks),
                (true, false) => None,
            }
        })
        .collect())
}
