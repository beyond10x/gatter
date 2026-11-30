//! `.github/workflows/release.yml`: what a release is built for and what it carries, held
//! fixed here. The docs site reads its download section from the same workflow, so the page
//! and the workflow cannot drift; a change of a target, of the archive name or of the checksum
//! file changes this test too.

use std::path::{Path, PathBuf};
use std::process::Command;

use gatter_xtask::nextest_config::{TEST_LIMIT_MS, check};
use gatter_xtask::workflow::nextest_profiles;

/// The targets a release is built for, with the runner each builds on, in the matrix's order.
const TARGETS: [(&str, &str); 3] = [
    ("x86_64-unknown-linux-gnu", "ubuntu-22.04"),
    ("aarch64-unknown-linux-gnu", "ubuntu-22.04-arm"),
    ("x86_64-unknown-linux-musl", "ubuntu-22.04"),
];

/// The archive of one target, as the package job uploads it.
const ARCHIVE: &str = "dist/gatter-${{ env.VERSION }}-${{ matrix.target }}.tar.gz";

/// The checksum file of a release.
const SUMS: &str = "SHA256SUMS";

/// The artifact the bundle job uploads: the whole release.
const ARTIFACT: &str = "name: gatter-${{ env.VERSION }}-release";

const WORKFLOW: &str = ".github/workflows/release.yml";

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn read(relative: &str) -> String {
    let path = root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The lines of the job `job` of a workflow: from `  <job>:` to the next job or the end.
fn job(text: &str, job: &str) -> Vec<String> {
    let header = format!("  {job}:");
    let mut lines = text.lines().skip_while(|l| *l != header);
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("{WORKFLOW} has no job {job}"));
    std::iter::once(first)
        .chain(lines.take_while(|l| l.is_empty() || l.starts_with("   ")))
        .map(str::to_owned)
        .collect()
}

/// The `(target, runner)` pairs of the package matrix, in order.
fn matrix(text: &str) -> Vec<(String, String)> {
    let lines = job(text, "package");
    let mut pairs = Vec::new();
    let mut iter = lines.iter().map(|l| l.trim());
    while let Some(line) = iter.next() {
        if let Some(target) = line.strip_prefix("- target: ") {
            let runner = iter
                .next()
                .and_then(|l| l.strip_prefix("runner: "))
                .unwrap_or_else(|| panic!("{WORKFLOW}: target {target} has no runner"));
            pairs.push((target.to_owned(), runner.to_owned()));
        }
    }
    pairs
}

/// The output of a release script of the repository, run by `sh`.
fn script(name: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new("sh")
        .arg(root().join(".github/scripts").join(name))
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("run sh {name}: {e}"));
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// `version` of `[workspace.package]` in the workspace manifest.
fn workspace_version() -> String {
    let mut table = String::new();
    for line in read("Cargo.toml").lines() {
        if line.starts_with('[') {
            table = line.trim().to_owned();
        } else if table == "[workspace.package]"
            && let Some(value) = line.strip_prefix("version = ")
        {
            return value.trim_matches('"').to_owned();
        }
    }
    panic!("Cargo.toml has no version in [workspace.package]");
}

#[test]
fn the_release_targets_are_the_three_linux_targets_on_their_runners() {
    let found = matrix(&read(WORKFLOW));
    let wanted: Vec<(String, String)> = TARGETS
        .iter()
        .map(|(t, r)| ((*t).to_owned(), (*r).to_owned()))
        .collect();
    assert_eq!(found, wanted, "{WORKFLOW}: the package matrix");
    let (code, stdout, stderr) = script("release-package.sh", &["targets"]);
    assert_eq!(code, 0, "{stderr}");
    let listed: Vec<&str> = stdout.lines().collect();
    let targets: Vec<&str> = TARGETS.iter().map(|(t, _)| *t).collect();
    assert_eq!(listed, targets, "release-package.sh targets");
}

#[test]
fn the_archive_of_a_target_and_the_checksum_file_have_their_names() {
    let text = read(WORKFLOW);
    let package = job(&text, "package").join("\n");
    assert!(
        package.contains(&format!("path: {ARCHIVE}")),
        "{WORKFLOW}, job package: uploads {ARCHIVE}"
    );
    let bundle = job(&text, "bundle").join("\n");
    assert!(
        bundle.contains(ARTIFACT),
        "{WORKFLOW}, job bundle: {ARTIFACT}"
    );
    assert!(
        bundle.contains(&format!("dist/{SUMS}")),
        "{WORKFLOW}, job bundle: uploads dist/{SUMS}"
    );
    assert!(
        bundle.contains(r#"release-package.sh sums "$VERSION" dist"#),
        "{WORKFLOW}, job bundle: writes {SUMS} over the archives"
    );
    let (code, stdout, stderr) = script("release-package.sh", &["assets", "1.2.3"]);
    assert_eq!(code, 0, "{stderr}");
    let mut wanted: Vec<String> = TARGETS
        .iter()
        .map(|(t, _)| format!("gatter-1.2.3-{t}.tar.gz"))
        .collect();
    wanted.push(SUMS.to_owned());
    assert_eq!(stdout.lines().collect::<Vec<_>>(), wanted);
}

#[test]
fn the_workflow_runs_on_a_bare_version_tag_and_as_a_dry_run() {
    let text = read(WORKFLOW);
    for line in [
        "    tags: ['[0-9]+.[0-9]+.[0-9]+']",
        "  workflow_dispatch:",
        "      version:",
        "        required: true",
        "  pull_request:",
        "      - .github/workflows/release.yml",
        "      - .github/scripts/**",
        "      - CHANGELOG.md",
        "      - Cargo.toml",
    ] {
        assert!(
            text.lines().any(|l| l == line),
            "{WORKFLOW} has the line `{line}`"
        );
    }
    let gate = job(&text, "gate").join("\n");
    for call in [
        r#"push) version=$TAG; sh .github/scripts/release-check.sh "$version" ;;"#,
        r#"workflow_dispatch) version=$INPUT; sh .github/scripts/release-check.sh --dry-run "$version" ;;"#,
        "version=$(sh .github/scripts/release-package.sh version)",
        "run: task check",
    ] {
        assert!(gate.contains(call), "{WORKFLOW}, job gate: `{call}`");
    }
}

#[test]
fn the_workflow_reads_only_and_creates_no_tag_and_no_release() {
    let text = read(WORKFLOW);
    let mut blocks = 0;
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() == "permissions:" {
            blocks += 1;
            let indent = line.len() - line.trim_start().len();
            let body: Vec<&str> = lines[i + 1..]
                .iter()
                .take_while(|l| l.len() - l.trim_start().len() > indent)
                .map(|l| l.trim())
                .collect();
            assert_eq!(body, ["contents: read"], "{WORKFLOW}: line {}", i + 1);
        }
    }
    assert_eq!(
        blocks, 4,
        "{WORKFLOW}: the workflow and each of its three jobs"
    );
    for word in [
        "write",
        "gh release",
        "release create",
        "git tag",
        "git push",
        "secrets.",
    ] {
        assert!(!text.contains(word), "{WORKFLOW} names `{word}`");
    }
}

#[test]
fn every_action_is_pinned_by_a_commit() {
    let text = read(WORKFLOW);
    let uses: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().trim_start_matches("- ").strip_prefix("uses: "))
        .collect();
    assert!(uses.len() >= 4, "{uses:?}");
    for action in uses {
        let (_, pin) = action
            .split_once('@')
            .unwrap_or_else(|| panic!("{WORKFLOW}: {action} has no pin"));
        assert!(
            pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()),
            "{WORKFLOW}: {action} is not pinned by a commit"
        );
    }
}

#[test]
fn the_binary_is_built_without_runner_paths_and_the_musl_one_is_proven_static() {
    let package = job(&read(WORKFLOW), "package").join("\n");
    for line in [
        r#"RUSTFLAGS="--remap-path-prefix=$HOME=/cargo-home --remap-path-prefix=$PWD=/src""#,
        r#"cargo build --locked --release --bin gatter --target "$TARGET""#,
        r#"sh .github/scripts/no-home-path.sh "target/$TARGET/release/gatter""#,
        r#"sh .github/scripts/static-check.sh "$binary""#,
        r#""alpine:$ALPINE_VERSION@sha256:$ALPINE_SHA256" /gatter --version)"#,
        r#"test "$printed" = "gatter $VERSION""#,
        r#"release-package.sh archive "$VERSION" "$TARGET" "target/$TARGET/release/gatter" dist"#,
    ] {
        assert!(package.contains(line), "{WORKFLOW}, job package: `{line}`");
    }
    let digest = package
        .lines()
        .find_map(|l| l.trim().strip_prefix("ALPINE_SHA256: "))
        .expect("the Alpine image is pinned by its digest");
    assert!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "{digest}"
    );
}

#[test]
fn the_nextest_profile_of_the_release_gate_kills_a_test_at_60_s() {
    let profiles = nextest_profiles(&read(WORKFLOW));
    assert!(!profiles.is_empty(), "{WORKFLOW} names no NEXTEST_PROFILE");
    let limits = check(&read(".config/nextest.toml")).unwrap();
    for profile in &profiles {
        let limit = limits.iter().find(|l| &l.profile == profile);
        let limit = limit.unwrap_or_else(|| panic!("profile {profile} is not declared"));
        assert!(limit.kill_after_ms <= TEST_LIMIT_MS, "{limit:?}");
    }
}

#[test]
fn every_crate_takes_the_workspace_version() {
    let version = workspace_version();
    let parts: Vec<&str> = version.split('.').collect();
    assert!(
        parts.len() == 3 && parts.iter().all(|p| p.parse::<u32>().is_ok()),
        "{version}"
    );
    let crates = root().join("crates");
    let mut count = 0;
    for entry in std::fs::read_dir(&crates).unwrap() {
        let manifest = entry.unwrap().path().join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        assert!(
            text.lines().any(|l| l == "version.workspace = true"),
            "{}: version.workspace = true",
            manifest.display()
        );
        assert!(
            !text.lines().any(|l| l.starts_with("version = ")),
            "{}: a version of its own",
            manifest.display()
        );
        count += 1;
    }
    assert!(count >= 6, "{count} crates");
}

#[test]
fn the_repository_has_the_section_of_its_version_and_may_be_dry_run() {
    let version = workspace_version();
    let (code, stdout, stderr) = script("release-package.sh", &["version"]);
    assert_eq!((code, stdout.trim()), (0, version.as_str()), "{stderr}");
    let (code, stdout, stderr) = script("release-check.sh", &["--dry-run", &version]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    let (code, stdout, stderr) = script("release-package.sh", &["notes", "--dry-run", &version]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.lines().any(|l| l.starts_with("- ")), "{stdout}");
    assert!(Path::new(&root().join("README.md")).is_file());
}

/// An archive holds LICENSE and README.md of the repository, and the crates name the license.
#[test]
fn the_files_an_archive_holds_exist_and_the_crates_name_the_license() {
    for file in ["LICENSE", "README.md"] {
        let text = read(file);
        assert!(!text.trim().is_empty(), "{file} is empty");
    }
    assert!(read("LICENSE").contains("Apache License"), "LICENSE");
    assert!(
        read("Cargo.toml")
            .lines()
            .any(|l| l == "license = \"Apache-2.0\""),
        "Cargo.toml: [workspace.package] license"
    );
}
