//! The search table of an example and its genetic front, computed by `gatter-variant` on the
//! calling thread and held to the example's `search.expect` and `search.genetic.expect`.

use gatter_core::{
    CompositeDocument, FrontMember, KpiBetter, MutationPoint, Number, SearchExpect,
    SearchResultRow, kpi_document,
};
use gatter_variant::{Genetic, Search, Sequential};
use serde::Serialize;

/// The data file `search.json`.
#[derive(Serialize)]
pub struct SearchData {
    format: &'static str,
    source: String,
    composite: String,
    mode: &'static str,
    require: Vec<String>,
    points: Vec<MutationPoint>,
    kpis: Vec<KpiColumn>,
    product: u64,
    rows: Vec<SearchResultRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front: Option<Vec<FrontMember>>,
}

/// The data file `genetic.json`.
#[derive(Serialize)]
pub struct GeneticData {
    format: &'static str,
    source: String,
    composite: String,
    parameters: Parameters,
    kpis: Vec<KpiColumn>,
    evaluated: u64,
    stillborn: u64,
    front: Vec<FrontMember>,
    /// Every variant of the exhaustive search with its verdict and KPIs, for the view to place
    /// the front among them.
    variants: Vec<SearchResultRow>,
}

#[derive(Serialize)]
struct Parameters {
    seed: u64,
    population: u64,
    generations: u64,
    crossover: u64,
    mutation: u64,
}

#[derive(Serialize)]
struct KpiColumn {
    name: String,
    unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    better: Option<KpiBetter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<Number>,
}

fn kpi_columns(document: &CompositeDocument) -> Vec<KpiColumn> {
    document
        .composite
        .kpis
        .iter()
        .map(|kpi| KpiColumn {
            name: kpi.name.as_str().to_owned(),
            unit: kpi.unit.clone(),
            better: kpi.better,
            min: kpi.min,
            max: kpi.max,
        })
        .collect()
}

/// The exhaustive search of the example at `file`, or `None` when it states no search.
pub fn search_expect(
    file: &str,
    document: &CompositeDocument,
) -> Result<Option<SearchExpect>, String> {
    let Some(section) = &document.search else {
        return Ok(None);
    };
    let search =
        Search::new(document).map_err(|refusal| format!("{file}: search refuses it: {refusal}"))?;
    let result = search
        .run(&Sequential)
        .map_err(|error| format!("{file}: search: {error}"))?;
    if let Some(expect) = &section.expect
        && result != *expect
    {
        let first = result
            .rows
            .iter()
            .zip(&expect.rows)
            .position(|(actual, stated)| actual != stated);
        return Err(match first {
            Some(row) => {
                format!("{file}: the kernel's search differs from `search.expect` at row {row}")
            }
            None => format!("{file}: the kernel's search differs from `search.expect`"),
        });
    }
    Ok(Some(result))
}

/// The search table of `result`, the exhaustive search of the example at `file`.
pub fn search_data(file: &str, document: &CompositeDocument, result: &SearchExpect) -> SearchData {
    let section = document.search.as_ref();
    SearchData {
        format: "gatter-docs-search/1",
        source: file.to_owned(),
        composite: document.composite.name.as_str().to_owned(),
        mode: "exhaustive",
        require: section
            .map(|section| {
                section
                    .require
                    .iter()
                    .map(|name| name.as_str().to_owned())
                    .collect()
            })
            .unwrap_or_default(),
        points: section
            .map(|section| section.points.clone())
            .unwrap_or_default(),
        kpis: kpi_columns(document),
        product: result.product,
        rows: result.rows.clone(),
        front: result.front.clone(),
    }
}

/// The genetic search of the example at `file`, or `None` when its search states none; `all`
/// is its exhaustive search.
pub fn genetic_data(
    file: &str,
    document: &CompositeDocument,
    all: &SearchExpect,
) -> Result<Option<GeneticData>, String> {
    let Some(section) = document
        .search
        .as_ref()
        .and_then(|section| section.genetic.as_ref())
    else {
        return Ok(None);
    };
    let genetic = Genetic::new(document, None)
        .map_err(|refusal| format!("{file}: the genetic search refuses it: {refusal}"))?;
    let result = genetic
        .run(&Sequential)
        .map_err(|error| format!("{file}: the genetic search: {error}"))?;
    if let Some(expect) = &section.expect
        && result != *expect
    {
        return Err(format!(
            "{file}: the kernel's genetic search differs from `search.genetic.expect`"
        ));
    }
    let parameters = genetic.parameters();
    Ok(Some(GeneticData {
        format: "gatter-docs-genetic/1",
        source: file.to_owned(),
        composite: document.composite.name.as_str().to_owned(),
        parameters: Parameters {
            seed: parameters.seed,
            population: parameters.population,
            generations: parameters.generations,
            crossover: parameters.crossover,
            mutation: parameters.mutation,
        },
        kpis: kpi_columns(document),
        evaluated: result.evaluated,
        stillborn: result.stillborn,
        front: result.front,
        variants: all.rows.clone(),
    }))
}

/// Holds the example's KPIs to its `kpi.expect`, when it states one.
pub fn check_kpis(file: &str, document: &CompositeDocument) -> Result<(), String> {
    let Some(expect) = document.kpi.as_ref().and_then(|kpi| kpi.expect.as_ref()) else {
        return Ok(());
    };
    let result = kpi_document(document).map_err(|error| format!("{file}: kpi: {error:?}"))?;
    if result != *expect {
        return Err(format!(
            "{file}: the kernel's KPIs differ from `kpi.expect`"
        ));
    }
    Ok(())
}
