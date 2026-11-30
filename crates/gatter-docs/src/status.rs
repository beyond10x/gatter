//! The status file of the site, `b10x-status/1`: what is built on `main` and what the design
//! names but no code does yet. The landing page's status section reads it.

use serde::Serialize;

/// The data file `status.json`.
#[derive(Serialize)]
pub struct StatusData {
    format: &'static str,
    source: &'static str,
    items: Vec<Item>,
}

#[derive(Serialize)]
struct Item {
    area: &'static str,
    label: &'static str,
    status: &'static str,
    detail: &'static str,
    href: &'static str,
}

const SHIPPED: &str = "shipped";
const DECIDED: &str = "decided";
const PLANNED: &str = "planned";

/// Each item: area, label, status, detail, link.
const ITEMS: [(&str, &str, &str, &str, &str); 16] = [
    (
        "Kernel",
        "The gatter/1 reader and check",
        SHIPPED,
        "Typed ports, compatibility rule 1, fan-in through merge, the combinational-loop check and composites nested to any depth, up to 65,536 atom instances.",
        "/docs/concepts#composites-and-nesting",
    ),
    (
        "Kernel",
        "23 atoms and 2 opaque kinds",
        SHIPPED,
        "Gates, mux, compare, map, records, merge, register, counter, timer, fsm, the behaviour-tree atoms, encode, decode and learned; harness_node and llm_node as oracles.",
        "/docs/concepts#atoms",
    ),
    (
        "Kernel",
        "Behaviour trees compile to fsm",
        SHIPPED,
        "sequence, fallback, parallel k of n, decorator, condition and action give success, failure or running each tick.",
        "/docs/examples/behaviour-tree",
    ),
    (
        "Commands",
        "gatter check and gatter run",
        SHIPPED,
        "check prints the obligations of an admitted composite; run plays every scenario tick by tick and names the first difference.",
        "/docs/commands#gatter-check",
    ),
    (
        "Exploration",
        "Exhaustive exploration",
        SHIPPED,
        "gatter explore walks every reachable state breadth-first, checks each invariant on every tick and prints the shortest failing trace.",
        "/docs/commands#gatter-explore",
    ),
    (
        "Search",
        "Exhaustive search over sparse variants",
        SHIPPED,
        "gatter search evaluates every combination of kind and source mutation points; a variant check refuses is recorded stillborn with its refusal.",
        "/docs/commands#gatter-search",
    ),
    (
        "Search",
        "KPIs, derived and measured",
        SHIPPED,
        "gatter kpi derives each KPI from a declared structure and measures it over the scenarios, side by side, and reports a gap beyond the tolerance.",
        "/docs/commands#gatter-kpi",
    ),
    (
        "Search",
        "Genetic search",
        SHIPPED,
        "gatter search --genetic searches the variants with a seeded genetic algorithm; its front is the same for every thread count.",
        "/docs/commands#gatter-search---genetic",
    ),
    (
        "Learned nodes",
        "Learned nodes through modelspec",
        SHIPPED,
        "A learned node is lowered to .mspec, trained by modelspec train through gatter learn, lifted from its .msckpt and evaluated on modelspec's CPU interpreter.",
        "/docs/concepts#learned-nodes",
    ),
    (
        "Distribution",
        "Release archives",
        DECIDED,
        "A release workflow builds an archive per target with SHA256SUMS; no release is published yet.",
        "/docs/getting-started",
    ),
    (
        "Kernel",
        "Contract rule 2 decided by enumeration",
        DECIDED,
        "Decided for finite domains up to 65,536 assignments; v0.1 admits every assumed input with an obligation instead.",
        "/docs/concepts#contracts-and-compatibility",
    ),
    (
        "Exploration",
        "Seeded random walks",
        PLANNED,
        "Random exploration of large or unbounded circuits, deterministic for any thread count.",
        "/docs/concepts#oracles",
    ),
    (
        "Exploration",
        "Reachability and bounded-response properties",
        PLANNED,
        "Properties are invariants over each tick today; reachability targets and \"within n ticks\" are not built.",
        "/docs/concepts#ticks-and-latency",
    ),
    (
        "Search",
        "The fit search mode",
        PLANNED,
        "Hill climbing with restarts over a fitness of KPIs; exhaustive and genetic are the modes built.",
        "/docs/commands#gatter-search",
    ),
    (
        "Kernel",
        "Oracle distributions and costs",
        PLANNED,
        "An oracle declares its outcomes; a distribution and a cost per outcome are not in v0.1.",
        "/docs/concepts#oracles",
    ),
    (
        "Kernel",
        "The schema type",
        PLANNED,
        "schema<id> for payloads checked by JSON Schema is not in v0.1.",
        "/docs/concepts#types",
    ),
];

/// The status data.
pub fn status_data() -> StatusData {
    StatusData {
        format: "b10x-status/1",
        source: "the merged code and spec/ of this commit, and docs/design/gatter-v0.1.md",
        items: ITEMS
            .iter()
            .map(|&(area, label, status, detail, href)| Item {
                area,
                label,
                status,
                detail,
                href,
            })
            .collect(),
    }
}
