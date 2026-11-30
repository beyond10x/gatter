//! The behaviour-tree atoms compiled to the `fsm` their rules give (rules `behaviour-tree`,
//! `sequence`, `fallback`, `parallel`, `decorator`, `condition` and `action` of
//! `spec/meta/semantics.yaml`). They have no evaluation rule of their own: `step` runs the
//! table built here. The children of a node are its inputs, in order; its one output is
//! `status`. A guard `x = v` is `eq`, `x != v` is `ne`, `all` and `any` are themselves.

use crate::catalog::STATUS;
use crate::instance::fsm::{Fsm, Transition};
use crate::name::Name;
use crate::predicate::BoundPredicate;
use crate::types::Value;

type Guard = BoundPredicate<usize>;

/// The most children of a node (rules `sequence`, `fallback` and `parallel`): it bounds the
/// table of a `parallel` to at most 70 sets per guard.
const CHILDREN_LIMIT: usize = 8;

/// The greatest `n` of a `decorator` (rule `decorator`): a `timeout` of it has 1025 states.
const COUNT_LIMIT: usize = 1024;

const SUCCESS: usize = 0;
const FAILURE: usize = 1;
const RUNNING: usize = 2;

/// The status at `index` of [`STATUS`].
fn status(index: usize) -> Value {
    STATUS
        .get(index)
        .map_or(Value::Absent, |word| Value::Variant(Name::kernel(word)))
}

/// `child = status`.
fn is(child: usize, word: usize) -> Guard {
    BoundPredicate::Eq(child, status(word))
}

fn transition(from: usize, when: Option<Guard>, to: usize, word: usize) -> Transition {
    Transition {
        from,
        when,
        to,
        out: vec![status(word)],
    }
}

/// An fsm of the states `s0` .. `s<count - 1>`.
fn table(count: usize, transitions: Vec<Transition>) -> Result<Fsm, String> {
    let states = (0..count)
        .map(|index| Name::new(format!("s{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Fsm {
        states,
        transitions,
    })
}

fn children_within_limit(children: usize) -> Result<(), String> {
    if children > CHILDREN_LIMIT {
        return Err(format!(
            "a node has at most {CHILDREN_LIMIT} children, not {children}"
        ));
    }
    Ok(())
}

/// Rules `sequence` (`pass` is `success`) and `fallback` (`pass` is `failure`): for each
/// child i in order, every child before it `pass` and i the other outcome, then the same
/// with i `running`; last, every child `pass`.
fn walk(children: usize, pass: usize, stop: usize) -> Result<Fsm, String> {
    children_within_limit(children)?;
    let mut transitions = Vec::with_capacity(2 * children + 1);
    for child in 0..children {
        for word in [stop, RUNNING] {
            let guard = if child == 0 {
                is(child, word)
            } else {
                BoundPredicate::All(
                    (0..child)
                        .map(|before| is(before, pass))
                        .chain([is(child, word)])
                        .collect(),
                )
            };
            transitions.push(transition(0, Some(guard), 0, word));
        }
    }
    let last = if children == 1 {
        is(0, pass)
    } else {
        BoundPredicate::All((0..children).map(|child| is(child, pass)).collect())
    };
    transitions.push(transition(0, Some(last), 0, pass));
    table(1, transitions)
}

/// Rule `sequence`.
pub(super) fn sequence(children: usize) -> Result<Fsm, String> {
    walk(children, SUCCESS, FAILURE)
}

/// Rule `fallback`.
pub(super) fn fallback(children: usize) -> Result<Fsm, String> {
    walk(children, FAILURE, SUCCESS)
}

/// Every set of `size` of the children `from..children`, each in increasing order, the sets
/// in lexicographic order, each appended to `prefix`.
fn subsets(
    from: usize,
    children: usize,
    size: usize,
    prefix: &mut Vec<usize>,
    found: &mut Vec<Vec<usize>>,
) {
    if prefix.len() == size {
        found.push(prefix.clone());
        return;
    }
    for child in from..children {
        prefix.push(child);
        subsets(child + 1, children, size, prefix, found);
        prefix.pop();
    }
}

/// `any` over every set of `size` children of `all(c = word for each c in the set)`.
fn quorum(children: usize, size: usize, word: usize) -> Guard {
    let mut sets = Vec::new();
    subsets(0, children, size, &mut Vec::with_capacity(size), &mut sets);
    BoundPredicate::Any(
        sets.into_iter()
            .map(|set| BoundPredicate::All(set.into_iter().map(|child| is(child, word)).collect()))
            .collect(),
    )
}

/// Rule `parallel`: k successes succeed, n - k + 1 failures fail, every child present is
/// `running`; k from 1 to the number of children n.
pub(super) fn parallel(children: usize, k: i64) -> Result<Fsm, String> {
    children_within_limit(children)?;
    let k = usize::try_from(k)
        .ok()
        .filter(|k| (1..=children).contains(k))
        .ok_or_else(|| format!("k is from 1 to the number of children, {children}, not {k}"))?;
    let present = BoundPredicate::All(
        (0..children)
            .map(|child| BoundPredicate::Ne(child, Value::Absent))
            .collect(),
    );
    table(
        1,
        vec![
            transition(0, Some(quorum(children, k, SUCCESS)), 0, SUCCESS),
            transition(
                0,
                Some(quorum(children, children - k + 1, FAILURE)),
                0,
                FAILURE,
            ),
            transition(0, Some(present), 0, RUNNING),
        ],
    )
}

/// The `n` of a `retry` or `timeout`: from 1 to [`COUNT_LIMIT`].
fn count(n: Option<i64>) -> Result<usize, String> {
    n.and_then(|n| usize::try_from(n).ok())
        .filter(|n| (1..=COUNT_LIMIT).contains(n))
        .ok_or_else(|| format!("`n` is from 1 to {COUNT_LIMIT}"))
}

/// Rule `decorator`: `invert`; `retry` n, the state the failures of the run; `timeout` n, the
/// state the ticks in a row the child was `running`. The child is input 0.
pub(super) fn decorator(mode: &str, n: Option<i64>) -> Result<Fsm, String> {
    match mode {
        "invert" => table(
            1,
            vec![
                transition(0, Some(is(0, SUCCESS)), 0, FAILURE),
                transition(0, Some(is(0, FAILURE)), 0, SUCCESS),
                transition(0, Some(is(0, RUNNING)), 0, RUNNING),
            ],
        ),
        "retry" => {
            let n = count(n)?;
            let mut transitions = Vec::with_capacity(3 * n);
            for state in 0..n {
                transitions.push(transition(state, Some(is(0, SUCCESS)), 0, SUCCESS));
                transitions.push(if state + 1 < n {
                    transition(state, Some(is(0, FAILURE)), state + 1, RUNNING)
                } else {
                    transition(state, Some(is(0, FAILURE)), 0, FAILURE)
                });
                transitions.push(transition(state, Some(is(0, RUNNING)), state, RUNNING));
            }
            table(n, transitions)
        }
        "timeout" => {
            let n = count(n)?;
            let mut transitions = Vec::with_capacity(3 * (n + 1));
            for state in 0..=n {
                transitions.push(transition(state, Some(is(0, SUCCESS)), 0, SUCCESS));
                transitions.push(transition(state, Some(is(0, FAILURE)), 0, FAILURE));
                transitions.push(if state < n {
                    transition(state, Some(is(0, RUNNING)), state + 1, RUNNING)
                } else {
                    transition(state, Some(is(0, RUNNING)), 0, FAILURE)
                });
            }
            table(n + 1, transitions)
        }
        other => Err(format!("`{other}` is no mode of a decorator")),
    }
}

/// Rule `condition`: the input `holds` (0).
pub(super) fn condition() -> Result<Fsm, String> {
    table(
        1,
        vec![
            transition(0, Some(BoundPredicate::Eq(0, Value::True)), 0, SUCCESS),
            transition(0, Some(BoundPredicate::Eq(0, Value::False)), 0, FAILURE),
        ],
    )
}

/// Rule `action`: the inputs `done` (0) and `failed` (1); `failed` wins, and with neither
/// the action is `running`.
pub(super) fn action() -> Result<Fsm, String> {
    table(
        1,
        vec![
            transition(0, Some(BoundPredicate::Eq(1, Value::True)), 0, FAILURE),
            transition(0, Some(BoundPredicate::Eq(0, Value::True)), 0, SUCCESS),
            transition(0, None, 0, RUNNING),
        ],
    )
}
