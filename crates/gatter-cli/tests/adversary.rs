//! Adversary cases for `gatter`: what it prints, read against the documents it claims to follow.

use gatter_core::ExploreExpect;

use crate::support::gatter_on;

/// The rule `explore` of `spec/meta/semantics.yaml`: "A state maps every instance with state, in
/// declaration order, to its value". `confirm.yaml` declares `held` before `ctl` and writes its
/// states that way; the trace names every exposed input, `req` before `ack`, as declared.
#[test]
fn explore_prints_each_state_and_tick_in_declaration_order() {
    let run = gatter_on("explore", "examples/confirm.yaml", &[]);
    let _: ExploreExpect = run.parsed("gatter explore");
    let lines: Vec<&str> = run.stdout.lines().collect();
    let mut checked = 0;
    for pair in lines.windows(2) {
        let (first, second) = (pair[0].trim_start(), pair[1].trim_start());
        if first.starts_with("- ctl:") || first.starts_with("- ack:") {
            panic!(
                "a state or tick starts with `{first}` then `{second}`; declared order is \
                 held, ctl and req, ack:\n{}",
                run.stdout
            );
        }
        if first.starts_with("- held:") || first.starts_with("- req:") {
            checked += 1;
        }
    }
    assert_eq!(checked, 7, "5 states and 2 trace ticks:\n{}", run.stdout);
}
