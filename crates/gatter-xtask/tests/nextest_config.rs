//! `.config/nextest.toml` kills a test at or before 60 s in every profile, the one CI uses included.

use std::path::PathBuf;

use gatter_xtask::nextest_config::{TEST_LIMIT_MS, check, kill_limits};
use gatter_xtask::workflow::nextest_profiles;

fn repository_file(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn every_profile_of_the_repository_kills_a_test_at_or_before_60_s() {
    let limits = check(&repository_file(".config/nextest.toml")).unwrap();
    assert!(limits.iter().any(|l| l.profile == "default"), "{limits:?}");
    for limit in &limits {
        assert!(limit.kill_after_ms <= TEST_LIMIT_MS, "{limit:?}");
    }
}

#[test]
fn the_profile_ci_uses_is_declared_and_held_to_the_limit() {
    let ci = nextest_profiles(&repository_file(".github/workflows/check.yml"));
    assert!(!ci.is_empty(), "check.yml names no NEXTEST_PROFILE");
    let limits = check(&repository_file(".config/nextest.toml")).unwrap();
    for profile in &ci {
        let limit = limits.iter().find(|l| &l.profile == profile);
        let limit = limit.unwrap_or_else(|| panic!("CI profile {profile} is not declared"));
        assert!(limit.kill_after_ms <= TEST_LIMIT_MS, "{limit:?}");
    }
}

#[test]
fn the_kill_time_is_period_times_terminate_after() {
    let text = "[profile.default]\nslow-timeout = { period = \"30s\", terminate-after = 2 }\n\
                [profile.ci]\nslow-timeout = { period = \"1m\", terminate-after = 1 } # one minute\n\
                [profile.ci.junit]\npath = \"junit.xml\"\n";
    let limits = kill_limits(text).unwrap();
    let pairs: Vec<_> = limits
        .iter()
        .map(|l| (l.profile.as_str(), l.kill_after_ms))
        .collect();
    assert_eq!(pairs, [("ci", 60_000), ("default", 60_000)]);
    assert!(check(text).is_ok());
}

#[test]
fn a_limit_over_60_s_fails_the_check() {
    let text = "[profile.default]\nslow-timeout = { period = \"30s\", terminate-after = 2 }\n\
                [profile.ci]\nslow-timeout = { period = \"40s\", terminate-after = 2 }\n";
    let err = check(text).unwrap_err();
    assert!(err.contains("ci"), "{err}");
}

#[test]
fn a_profile_that_never_kills_fails_the_check() {
    let text = "[profile.default]\nslow-timeout = \"60s\"\n";
    assert!(check(text).is_err());
    let text = "[profile.default]\nslow-timeout = { period = \"60s\" }\n";
    assert!(check(text).is_err());
}

#[test]
fn a_profile_without_its_own_limit_fails_the_check() {
    let text = "[profile.default]\nslow-timeout = { period = \"30s\", terminate-after = 2 }\n\
                [profile.ci]\nfail-fast = false\n";
    let err = check(text).unwrap_err();
    assert!(err.contains("ci"), "{err}");
    let text = "[profile.default]\nslow-timeout = { period = \"30s\", terminate-after = 2 }\n\
                [profile.ci.junit]\npath = \"junit.xml\"\n";
    assert!(check(text).is_err());
}

#[test]
fn an_override_that_raises_the_limit_fails_the_check() {
    let text = "[profile.default]\nslow-timeout = { period = \"30s\", terminate-after = 2 }\n\
                [[profile.default.overrides]]\nfilter = \"test(x)\"\n\
                slow-timeout = { period = \"120s\", terminate-after = 1 }\n";
    assert!(check(text).is_err());
}

#[test]
fn a_missing_default_profile_fails_the_check() {
    let text = "[profile.ci]\nslow-timeout = { period = \"30s\", terminate-after = 2 }\n";
    assert!(check(text).is_err());
}

#[test]
fn an_unreadable_form_fails_the_check() {
    for text in [
        "[profile.default.slow-timeout]\nperiod = \"30s\"\nterminate-after = 2\n",
        "[profile.default]\nslow-timeout.period = \"30s\"\n",
        "profile.default.slow-timeout = { period = \"30s\", terminate-after = 2 }\n",
        "[profile.default]\nslow-timeout = { period = \"30 fortnights\", terminate-after = 2 }\n",
    ] {
        assert!(check(text).is_err(), "{text}");
    }
}

#[test]
fn the_workflow_profile_is_read_from_its_env() {
    let text = "env:\n  CARGO_TERM_COLOR: always\n  NEXTEST_PROFILE: ci\n";
    assert_eq!(nextest_profiles(text), ["ci"]);
    assert!(nextest_profiles("env:\n  X: y\n").is_empty());
}
