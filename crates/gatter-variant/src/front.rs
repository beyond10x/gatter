//! The Pareto front and non-dominated ranks (rule `front` of `spec/meta/semantics.yaml`, design
//! § 7.4): over the variants that pass, by the value of every KPI in declaration order.

use std::cmp::Ordering;

use gatter_core::{FrontMember, KpiBetter, SearchResultRow, Verdict};

/// The vector of a row that passes: the value of every KPI in declaration order; `None` for a
/// row with any other verdict, which is on no front and dominates nothing.
pub(crate) fn vector(row: &SearchResultRow) -> Option<Vec<f64>> {
    match (row.verdict, &row.kpis) {
        (Verdict::Passes, Some(kpis)) => Some(kpis.vector()),
        _ => None,
    }
}

/// Whether `x` dominates `y`: not worse for every KPI and better for one, compared as
/// binary64. Equal vectors do not dominate each other.
pub(crate) fn dominates(better: &[KpiBetter], x: &[f64], y: &[f64]) -> bool {
    let mut strictly = false;
    for ((direction, x), y) in better.iter().zip(x).zip(y) {
        let (worse, improves) = match direction {
            KpiBetter::Lower => (x > y, x < y),
            KpiBetter::Higher => (x < y, x > y),
        };
        if worse {
            return false;
        }
        strictly |= improves;
    }
    strictly
}

/// The front of `rows` (rule `front`): those that pass and that no other row that passes
/// dominates, in the order given, each with its delta and KPI values.
pub(crate) fn front<'a>(
    better: &[KpiBetter],
    rows: impl IntoIterator<Item = &'a SearchResultRow>,
) -> Vec<FrontMember> {
    let passing: Vec<(&SearchResultRow, Vec<f64>)> = rows
        .into_iter()
        .filter_map(|row| vector(row).map(|vector| (row, vector)))
        .collect();
    let ranks = ranks(
        better,
        &passing
            .iter()
            .map(|(_, vector)| Some(vector.clone()))
            .collect::<Vec<_>>(),
    );
    passing
        .iter()
        .zip(ranks)
        .filter(|(_, rank)| *rank == 0)
        .filter_map(|((row, _), _)| {
            Some(FrontMember {
                delta: row.delta.clone(),
                kpis: row.kpis.clone()?,
            })
        })
        .collect()
}

/// The rank of each member in non-dominated sorting over the members with a vector (rule
/// `genetic`): 0 for those no other dominates, 1 for those no other dominates once rank 0 is
/// removed, and so on; a member with no vector has the rank that follows the last of those.
///
/// A member's rank is one more than the greatest rank of the members that dominate it, and a
/// member that dominates another comes first in the order of the vectors oriented so that
/// lower is better and compared lexicographically, so one pass in that order ranks every
/// member.
pub(crate) fn ranks(better: &[KpiBetter], vectors: &[Option<Vec<f64>>]) -> Vec<usize> {
    let oriented: Vec<Option<Vec<f64>>> = vectors
        .iter()
        .map(|vector| {
            vector.as_ref().map(|vector| {
                vector
                    .iter()
                    .zip(better)
                    .map(|(value, direction)| match direction {
                        KpiBetter::Lower => *value,
                        KpiBetter::Higher => -*value,
                    })
                    .collect()
            })
        })
        .collect();
    let mut order: Vec<usize> = (0..vectors.len())
        .filter(|index| oriented.get(*index).is_some_and(Option::is_some))
        .collect();
    order.sort_by(|left, right| {
        let vector = |index: &usize| oriented.get(*index).and_then(Option::as_ref);
        match (vector(left), vector(right)) {
            (Some(left), Some(right)) => lexicographic(left, right),
            _ => Ordering::Equal,
        }
    });
    let mut ranks: Vec<Option<usize>> = vec![None; vectors.len()];
    for (position, &member) in order.iter().enumerate() {
        let Some(Some(vector)) = vectors.get(member) else {
            continue;
        };
        let rank = order
            .iter()
            .take(position)
            .filter(|earlier| {
                vectors
                    .get(**earlier)
                    .and_then(Option::as_ref)
                    .is_some_and(|other| dominates(better, other, vector))
            })
            .filter_map(|earlier| ranks.get(*earlier).copied().flatten())
            .map(|rank| rank + 1)
            .max()
            .unwrap_or(0);
        if let Some(slot) = ranks.get_mut(member) {
            *slot = Some(rank);
        }
    }
    let last = ranks.iter().flatten().max().map_or(0, |rank| rank + 1);
    ranks.into_iter().map(|rank| rank.unwrap_or(last)).collect()
}

fn lexicographic(left: &[f64], right: &[f64]) -> Ordering {
    left.iter()
        .zip(right)
        .map(|(left, right)| left.partial_cmp(right).unwrap_or(Ordering::Equal))
        .find(|ordering| *ordering != Ordering::Equal)
        .unwrap_or(Ordering::Equal)
}
