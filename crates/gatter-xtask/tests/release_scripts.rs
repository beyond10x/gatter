//! The release scripts of `.github/scripts/`, run on fixture trees: each case copies the
//! scripts into a directory of its own with a manifest, a changelog, LICENSE and README.md of
//! its own, so the scripts read the fixture as their repository. No network, no build, no tag.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPTS: [&str; 5] = [
    "release-check.sh",
    "release-package.sh",
    "release-verify.sh",
    "static-check.sh",
    "no-home-path.sh",
];

const TARGETS: [&str; 3] = [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];

const MANIFEST: &str = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"1.2.3\"\n\
                        edition = \"2024\"\nrepository = \"https://github.com/example/gatter\"\n";

const CHANGELOG: &str = "# Changelog\n\n## [1.2.3] - 2026-11-30\n\n### Added\n\n- A first change\n\
                         - A second change\n\n## [1.2.2] - 2026-11-01\n\n### Fixed\n\n- An old fix\n";

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

/// A repository of its own for one case.
struct Fixture {
    root: PathBuf,
    path: Option<PathBuf>,
    /// The `HOME` the scripts see, when not the test's own.
    home: Option<String>,
}

impl Fixture {
    fn new(case: &str) -> Fixture {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("release-scripts")
            .join(case);
        if root.exists() {
            std::fs::remove_dir_all(&root).unwrap();
        }
        std::fs::create_dir_all(root.join(".github/scripts")).unwrap();
        for script in SCRIPTS {
            std::fs::copy(
                crate::release::root().join(".github/scripts").join(script),
                root.join(".github/scripts").join(script),
            )
            .unwrap_or_else(|e| panic!("copy {script}: {e}"));
        }
        let fixture = Fixture {
            root,
            path: None,
            home: None,
        };
        fixture.write("Cargo.toml", MANIFEST);
        fixture.write("CHANGELOG.md", CHANGELOG);
        fixture.write("LICENSE", "a license\n");
        fixture.write("README.md", "# gatter\n");
        fixture
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    /// An executable shell script at `relative` that runs `body`.
    fn executable(&self, relative: &str, body: &str) -> PathBuf {
        let path = self.write(relative, &format!("#!/bin/sh\n{body}\n"));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// A stand-in for `gatter` that prints `printed` for `--version`.
    fn binary(&self, relative: &str, printed: &str) -> PathBuf {
        self.executable(relative, &format!("echo '{printed}'"))
    }

    fn run(&self, script: &str, args: &[&str]) -> Out {
        let mut command = Command::new("sh");
        command
            .arg(self.root.join(".github/scripts").join(script))
            .args(args)
            .current_dir(&self.root)
            .env("TMPDIR", self.root.join("tmp"));
        std::fs::create_dir_all(self.root.join("tmp")).unwrap();
        if let Some(home) = &self.home {
            command.env("HOME", home);
        }
        if let Some(bin) = &self.path {
            let path = std::env::var("PATH").unwrap_or_default();
            command.env("PATH", format!("{}:{path}", bin.display()));
        }
        let out = command
            .output()
            .unwrap_or_else(|e| panic!("sh {script}: {e}"));
        Out {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// The three archives of 1.2.3 and their SHA256SUMS under `dist`.
    fn release(&self) {
        for target in TARGETS {
            let binary = self.binary(&format!("build/{target}/gatter"), "gatter 1.2.3");
            let out = self.run(
                "release-package.sh",
                &["archive", "1.2.3", target, binary.to_str().unwrap(), "dist"],
            );
            assert_eq!(out.code, 0, "{target}: {}", out.stderr);
        }
        let out = self.run("release-package.sh", &["sums", "1.2.3", "dist"]);
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
}

fn tar_list(archive: &Path, verbose: bool) -> Vec<String> {
    let flags = if verbose { "-tvzf" } else { "-tzf" };
    let out = Command::new("tar")
        .arg(flags)
        .arg(archive)
        .output()
        .unwrap();
    assert!(out.status.success(), "tar {flags} {}", archive.display());
    let mut lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    lines.sort();
    lines
}

// release-check.sh

#[test]
fn release_check_passes_a_tag_that_is_the_version_with_a_dated_section() {
    let f = Fixture::new("check-pass");
    let out = f.run("release-check.sh", &["1.2.3"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("equals the workspace version"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("changes: 2"), "{}", out.stdout);
}

#[test]
fn release_check_refuses_a_tag_that_is_not_the_workspace_version() {
    let f = Fixture::new("check-other-version");
    f.write("CHANGELOG.md", &CHANGELOG.replace("1.2.3", "1.2.4"));
    let out = f.run("release-check.sh", &["1.2.4"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stderr.contains("not the workspace version 1.2.3"),
        "{}",
        out.stderr
    );
    for tag in ["v1.2.3", "1.2", "1.2.3-rc.1"] {
        let out = f.run("release-check.sh", &[tag]);
        assert_eq!(out.code, 1, "{tag}");
        assert!(
            out.stderr.contains("no version of the form"),
            "{tag}: {}",
            out.stderr
        );
    }
    let f = Fixture::new("check-no-workspace-version");
    f.write(
        "Cargo.toml",
        "[workspace]\nmembers = []\n\n[package]\nversion = \"1.2.3\"\n",
    );
    let out = f.run("release-check.sh", &["1.2.3"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("no version in [workspace.package]"),
        "{}",
        out.stderr
    );
}

#[test]
fn release_check_refuses_an_unreleased_section_unless_it_is_a_dry_run() {
    let f = Fixture::new("check-unreleased");
    f.write(
        "CHANGELOG.md",
        &CHANGELOG.replace("## [1.2.3] - 2026-11-30", "## [1.2.3] - Unreleased"),
    );
    let out = f.run("release-check.sh", &["1.2.3"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stderr.contains("## [1.2.3] - <YYYY-MM-DD>"),
        "{}",
        out.stderr
    );
    let out = f.run("release-check.sh", &["--dry-run", "1.2.3"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = f.run("release-check.sh", &["--dry-run", "1.2.4"]);
    assert_eq!(out.code, 1, "a dry run still checks the workspace version");
}

#[test]
fn release_check_refuses_a_section_without_a_change_or_a_calendar_date() {
    let f = Fixture::new("check-section");
    f.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.2.3] - 2026-11-30\n\n### Added\n\n",
    );
    let out = f.run("release-check.sh", &["1.2.3"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("holds no change line"),
        "{}",
        out.stderr
    );
    f.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.2.3] - 2026-11-30\n\n- unheaded\n",
    );
    assert_eq!(
        f.run("release-check.sh", &["1.2.3"]).code,
        1,
        "a bullet without heading"
    );
    f.write(
        "CHANGELOG.md",
        &CHANGELOG.replace("2026-11-30", "2026-02-30"),
    );
    let out = f.run("release-check.sh", &["1.2.3"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("names no date of the calendar"),
        "{}",
        out.stderr
    );
    f.write("CHANGELOG.md", "# Changelog\n");
    assert_eq!(f.run("release-check.sh", &["1.2.3"]).code, 1, "no section");
    assert_eq!(f.run("release-check.sh", &[]).code, 2, "no tag");
}

// release-package.sh

#[test]
fn an_archive_holds_one_directory_with_gatter_license_and_readme() {
    let f = Fixture::new("package-archive");
    f.release();
    for target in TARGETS {
        let name = format!("gatter-1.2.3-{target}");
        let archive = f.root.join("dist").join(format!("{name}.tar.gz"));
        let wanted: Vec<String> = ["/", "/LICENSE", "/README.md", "/gatter"]
            .iter()
            .map(|m| format!("{name}{m}"))
            .collect();
        assert_eq!(tar_list(&archive, false), wanted, "{target}");
        let modes: Vec<String> = tar_list(&archive, true)
            .iter()
            .map(|l| l.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
            .collect();
        assert_eq!(
            modes,
            [
                "-rw-r--r-- 0/0",
                "-rw-r--r-- 0/0",
                "-rwxr-xr-x 0/0",
                "drwxr-xr-x 0/0"
            ],
            "{target}"
        );
        assert!(
            !f.root.join("dist").join(&name).exists(),
            "the directory is removed"
        );
    }
}

#[test]
fn an_archive_is_refused_for_a_binary_of_another_version_or_an_unknown_target() {
    let f = Fixture::new("package-refusals");
    let wrong = f.binary("build/old/gatter", "gatter 1.2.2");
    let out = f.run(
        "release-package.sh",
        &[
            "archive",
            "1.2.3",
            TARGETS[0],
            wrong.to_str().unwrap(),
            "dist",
        ],
    );
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("not \"gatter 1.2.3\""),
        "{}",
        out.stderr
    );
    let two = f.executable("build/two/gatter", "echo 'gatter 1.2.3'; echo more");
    let out = f.run(
        "release-package.sh",
        &[
            "archive",
            "1.2.3",
            TARGETS[0],
            two.to_str().unwrap(),
            "dist",
        ],
    );
    assert_eq!(out.code, 1, "a second line is refused");
    let failing = f.executable("build/fail/gatter", "echo 'gatter 1.2.3'; exit 3");
    let out = f.run(
        "release-package.sh",
        &[
            "archive",
            "1.2.3",
            TARGETS[0],
            failing.to_str().unwrap(),
            "dist",
        ],
    );
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("exits 3"), "{}", out.stderr);
    let good = f.binary("build/good/gatter", "gatter 1.2.3");
    let out = f.run(
        "release-package.sh",
        &[
            "archive",
            "1.2.3",
            "x86_64-apple-darwin",
            good.to_str().unwrap(),
            "dist",
        ],
    );
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("no target of a release"),
        "{}",
        out.stderr
    );
    assert!(
        !f.root.join("dist").exists()
            || std::fs::read_dir(f.root.join("dist"))
                .unwrap()
                .next()
                .is_none()
    );
}

#[test]
fn sums_list_every_archive_and_refuse_a_missing_one() {
    let f = Fixture::new("package-sums");
    f.release();
    let sums = std::fs::read_to_string(f.root.join("dist/SHA256SUMS")).unwrap();
    let names: Vec<&str> = sums
        .lines()
        .map(|l| l.split_whitespace().nth(1).unwrap())
        .collect();
    let wanted: Vec<String> = TARGETS
        .iter()
        .map(|t| format!("gatter-1.2.3-{t}.tar.gz"))
        .collect();
    assert_eq!(names, wanted);
    std::fs::remove_file(
        f.root
            .join(format!("dist/gatter-1.2.3-{}.tar.gz", TARGETS[1])),
    )
    .unwrap();
    let out = f.run("release-package.sh", &["sums", "1.2.3", "dist"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains(TARGETS[1]), "{}", out.stderr);
}

#[test]
fn notes_are_the_section_of_the_version_without_its_heading() {
    let f = Fixture::new("package-notes");
    let out = f.run("release-package.sh", &["notes", "1.2.3"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "### Added\n\n- A first change\n- A second change\n"
    );
    let out = f.run("release-package.sh", &["notes", "1.2.2"]);
    assert_eq!(out.stdout, "### Fixed\n\n- An old fix\n");
    f.write(
        "CHANGELOG.md",
        &CHANGELOG.replace("## [1.2.3] - 2026-11-30", "## [1.2.3] - Unreleased"),
    );
    assert_eq!(f.run("release-package.sh", &["notes", "1.2.3"]).code, 1);
    let out = f.run("release-package.sh", &["notes", "--dry-run", "1.2.3"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.starts_with("### Added\n"), "{}", out.stdout);
    assert_eq!(f.run("release-package.sh", &["notes", "9.9.9"]).code, 1);
}

#[test]
fn version_prints_the_workspace_version() {
    let f = Fixture::new("package-version");
    let out = f.run("release-package.sh", &["version"]);
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (0, "1.2.3\n"),
        "{}",
        out.stderr
    );
    f.write("Cargo.toml", "[workspace]\nmembers = []\n");
    assert_eq!(f.run("release-package.sh", &["version"]).code, 1);
    assert_eq!(f.run("release-package.sh", &["frobnicate"]).code, 2);
}

// static-check.sh and no-home-path.sh

#[test]
fn static_check_refuses_a_binary_that_loads_a_library_and_a_file_that_is_no_binary() {
    let f = Fixture::new("static");
    let this = std::env::current_exe().unwrap();
    let out = f.run("static-check.sh", &[this.to_str().unwrap()]);
    if cfg!(target_feature = "crt-static") {
        assert_eq!(out.code, 0, "{}", out.stderr);
    } else {
        assert_eq!(out.code, 1, "{}", out.stdout);
        assert!(out.stderr.contains("a NEEDED entry"), "{}", out.stderr);
        assert!(out.stderr.contains("program interpreter"), "{}", out.stderr);
    }
    let text = f.write("text", "no binary\n");
    assert_eq!(f.run("static-check.sh", &[text.to_str().unwrap()]).code, 1);
    assert_eq!(f.run("static-check.sh", &["missing"]).code, 1);
    assert_eq!(f.run("static-check.sh", &[]).code, 2);
}

#[test]
fn static_check_passes_a_binary_without_needed_entries_and_interpreter() {
    let mut f = Fixture::new("static-pass");
    f.executable(
        "bin/readelf",
        "case $1 in\n  -d) echo 'There is no dynamic section in this file.' ;;\n  \
         -l) echo 'Program Headers:'; echo '  LOAD 0x0' ;;\nesac",
    );
    f.path = Some(f.root.join("bin"));
    let binary = f.write("gatter", "stand-in\n");
    let out = f.run("static-check.sh", &[binary.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("static"), "{}", out.stdout);
}

#[test]
fn no_home_path_refuses_a_file_that_names_a_home_directory() {
    let mut f = Fixture::new("home-path");
    let clean = f.write("clean", "/src/crates/gatter-cli/src/main.rs\n");
    let out = f.run("no-home-path.sh", &[clean.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    f.home = Some("/builder".to_owned());
    let dirty = f.write("dirty", "\0/builder/work/gatter/src/main.rs\0");
    let out = f.run("no-home-path.sh", &[dirty.to_str().unwrap()]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("/builder/work"), "{}", out.stderr);
    let out = f.run("no-home-path.sh", &[clean.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
}

// release-verify.sh

fn description(author: &str, extra: &str) -> String {
    let mut assets: Vec<String> = TARGETS
        .iter()
        .map(|t| format!("{{\"name\":\"gatter-1.2.3-{t}.tar.gz\",\"state\":\"uploaded\"}}"))
        .collect();
    assets.push("{\"name\":\"SHA256SUMS\",\"state\":\"uploaded\"}".to_owned());
    if !extra.is_empty() {
        assets.push(format!("{{\"name\":\"{extra}\",\"state\":\"uploaded\"}}"));
    }
    format!(
        "{{\"tagName\":\"1.2.3\",\"isDraft\":false,\"isPrerelease\":false,\
         \"author\":{{\"login\":\"{author}\"}},\"assets\":[{}]}}",
        assets.join(",")
    )
}

/// A fixture with a published release of 1.2.3 on disk and a `readelf` that reads every file
/// as static.
fn published(case: &str) -> Fixture {
    let mut f = Fixture::new(case);
    f.release();
    f.executable(
        "bin/readelf",
        "case $1 in\n  -d) echo 'There is no dynamic section in this file.' ;;\n  \
         -l) echo 'Program Headers:' ;;\nesac",
    );
    f.path = Some(f.root.join("bin"));
    f.write("release.json", &description("b10x-bot[bot]", ""));
    f
}

#[test]
fn release_verify_passes_a_release_of_the_bot_with_its_four_assets() {
    let f = published("verify-pass");
    let out = f.run(
        "release-verify.sh",
        &["1.2.3", "--description", "release.json", "--assets", "dist"],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("prints \"gatter 1.2.3\""),
        "{}",
        out.stdout
    );
}

#[test]
fn release_verify_refuses_another_author_another_asset_and_a_changed_archive() {
    let f = published("verify-refusals");
    let args = ["1.2.3", "--description", "release.json", "--assets", "dist"];
    f.write("release.json", &description("someone", ""));
    let out = f.run("release-verify.sh", &args);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("not b10x-bot[bot]"), "{}", out.stderr);
    f.write("release.json", &description("b10x-bot[bot]", "extra.zip"));
    let out = f.run("release-verify.sh", &args);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("extra.zip"), "{}", out.stderr);
    f.write("release.json", &description("b10x-bot[bot]", ""));
    let archive = f
        .root
        .join(format!("dist/gatter-1.2.3-{}.tar.gz", TARGETS[2]));
    let mut bytes = std::fs::read(&archive).unwrap();
    bytes.push(0);
    std::fs::write(&archive, bytes).unwrap();
    let out = f.run("release-verify.sh", &args);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("sha256sum -c SHA256SUMS fails"),
        "{}",
        out.stderr
    );
}
