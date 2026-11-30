//! What the CI workflow sets for the test step.

/// Every value the workflow text gives `NEXTEST_PROFILE` (`NEXTEST_PROFILE: <name>` lines).
pub fn nextest_profiles(workflow: &str) -> Vec<String> {
    workflow
        .lines()
        .filter_map(|line| line.trim().strip_prefix("NEXTEST_PROFILE:"))
        .map(|value| value.trim().trim_matches(['"', '\'']).to_string())
        .filter(|value| !value.is_empty())
        .collect()
}
