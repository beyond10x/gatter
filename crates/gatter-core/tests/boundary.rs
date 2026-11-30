//! The IO-free boundary (design § 2 G1, § 8): no kernel crate depends, directly or through
//! another crate, on a crate that does IO, reads a clock or a randomness source, or starts
//! threads; and no kernel source names `std::fs`, `std::net`, `std::time`, `std::env`,
//! `std::process` or `std::thread`.
//!
//! Each half has a positive control: the same function run on input that must fail it does.
//! The dependency halves read `cargo metadata`, which cargo computes, not this file.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value as Json;

/// The kernel crates. A new kernel crate (`gatter-explore`, `gatter-variant`) is one more line.
const KERNEL_CRATES: &[&str] = &["gatter-core", "gatter-explore", "gatter-variant"];

/// Crates that do IO, read a clock or a randomness source, or start threads.
const FORBIDDEN: &[&str] = &[
    "async-io",
    "async-std",
    "axum",
    "chrono",
    "crossbeam",
    "crossbeam-channel",
    "crossbeam-utils",
    "ctrlc",
    "curl",
    "dirs",
    "dirs-sys",
    "fs-err",
    "fs_extra",
    "getrandom",
    "glob",
    "h2",
    "home",
    "hyper",
    "ignore",
    "libc",
    "memmap2",
    "mio",
    "nix",
    "notify",
    "num_cpus",
    "rand",
    "rayon",
    "rayon-core",
    "reqwest",
    "rustix",
    "signal-hook",
    "smol",
    "socket2",
    "tempfile",
    "threadpool",
    "time",
    "tokio",
    "tonic",
    "ureq",
    "walkdir",
    "wasi",
    "winapi",
    "windows-sys",
];

/// The `std` modules that can do IO, read the clock or the environment, or start processes and
/// threads.
const FORBIDDEN_MODULES: &[&str] = &["fs", "net", "time", "env", "process", "thread"];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn metadata() -> Json {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .current_dir(workspace_root())
        .output()
        .expect("cargo metadata starts");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON")
}

fn array<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json.get(key)
        .and_then(Json::as_array)
        .map_or(&[], Vec::as_slice)
}

fn text<'a>(json: &'a Json, key: &str) -> &'a str {
    json.get(key).and_then(Json::as_str).unwrap_or_default()
}

/// The workspace package named `name`.
fn package<'a>(metadata: &'a Json, name: &str) -> &'a Json {
    array(metadata, "packages")
        .iter()
        .find(|package| {
            text(package, "name") == name && package.get("source").is_some_and(Json::is_null)
        })
        .unwrap_or_else(|| panic!("{name} is no workspace package in cargo metadata"))
}

/// Every crate `name` declares as a normal or build dependency; dev-dependencies are the
/// tests', which may do IO.
fn declared(metadata: &Json, name: &str) -> Vec<String> {
    array(package(metadata, name), "dependencies")
        .iter()
        .filter(|dependency| text(dependency, "kind") != "dev")
        .map(|dependency| text(dependency, "name").to_owned())
        .collect()
}

/// Every crate cargo resolves into `name`'s build through normal and build edges, without
/// `name` itself.
fn closure(metadata: &Json, name: &str) -> Vec<String> {
    let root = text(package(metadata, name), "id").to_owned();
    let nodes = metadata
        .get("resolve")
        .map_or(&[][..], |resolve| array(resolve, "nodes"));
    let package_name = |id: &str| {
        array(metadata, "packages")
            .iter()
            .find(|package| text(package, "id") == id)
            .map(|package| text(package, "name").to_owned())
            .unwrap_or_else(|| panic!("{id} is no package"))
    };
    let mut seen = vec![root.clone()];
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let node = nodes
            .iter()
            .find(|node| text(node, "id") == id)
            .unwrap_or_else(|| panic!("{id} is not resolved"));
        for dependency in array(node, "deps") {
            let linked = array(dependency, "dep_kinds")
                .iter()
                .any(|kind| text(kind, "kind") != "dev");
            let target = text(dependency, "pkg").to_owned();
            if linked && !seen.contains(&target) {
                seen.push(target.clone());
                stack.push(target);
            }
        }
    }
    let mut names: Vec<String> = seen.iter().skip(1).map(|id| package_name(id)).collect();
    names.sort();
    names.dedup();
    names
}

fn offenders(names: &[String], forbidden: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|name| forbidden.contains(&name.as_str()))
        .cloned()
        .collect()
}

/// Every use of a forbidden `std` module in `source`: `std::fs`, `::std::net::...`, and
/// `std::{.., thread, ..}`.
fn io_uses(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(index) = rest.find("std::") {
        let before = rest[..index].chars().next_back();
        let after = &rest[index + "std::".len()..];
        rest = after;
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let paths: Vec<&str> = match after.strip_prefix('{') {
            Some(group) => top_level_items(group),
            None => vec![after],
        };
        for path in paths {
            let head: String = path
                .trim_start()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if FORBIDDEN_MODULES.contains(&head.as_str()) {
                found.push(format!("std::{head}"));
            }
        }
    }
    found
}

/// The items of a `use` group up to its closing brace, split at its top-level commas.
fn top_level_items(group: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut depth = 0_usize;
    let mut start = 0;
    for (index, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => {
                items.push(&group[start..index]);
                return items;
            }
            '}' => depth -= 1,
            ',' if depth == 0 => {
                items.push(&group[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    items.push(&group[start..]);
    items
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn scan(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_files(dir, &mut files);
    assert!(!files.is_empty(), "{} holds no Rust source", dir.display());
    files
        .iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(file)
                .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            io_uses(&source)
                .into_iter()
                .map(move |found| format!("{}: {found}", file.display()))
        })
        .collect()
}

/// A metadata document in cargo's shape: `kernel` declares `helper` and, for its tests,
/// `tester`; `helper` links `tokio`.
const FIXTURE: &str = r#"{
  "packages": [
    {"id": "k", "name": "kernel", "source": null,
     "dependencies": [{"name": "helper", "kind": null}, {"name": "tester", "kind": "dev"}]},
    {"id": "h", "name": "helper", "source": "registry", "dependencies": [{"name": "tokio", "kind": null}]},
    {"id": "t", "name": "tokio", "source": "registry", "dependencies": []},
    {"id": "d", "name": "tester", "source": "registry", "dependencies": []}
  ],
  "resolve": {"nodes": [
    {"id": "k", "deps": [
      {"name": "helper", "pkg": "h", "dep_kinds": [{"kind": null, "target": null}]},
      {"name": "tester", "pkg": "d", "dep_kinds": [{"kind": "dev", "target": null}]}]},
    {"id": "h", "deps": [{"name": "tokio", "pkg": "t", "dep_kinds": [{"kind": null, "target": null}]}]},
    {"id": "t", "deps": []},
    {"id": "d", "deps": []}
  ]}
}"#;

#[test]
fn kernel_crates_declare_nothing_forbidden() {
    let metadata = metadata();
    for name in KERNEL_CRATES {
        let declared = declared(&metadata, name);
        assert!(
            !declared.is_empty(),
            "{name} declares nothing, so this case proves nothing"
        );
        assert_eq!(
            offenders(&declared, FORBIDDEN),
            Vec::<String>::new(),
            "{name} declares {declared:?}"
        );
    }
}

#[test]
fn the_declared_scan_fails_on_a_declared_crate() {
    let fixture: Json = serde_json::from_str(FIXTURE).expect("the fixture is JSON");
    assert_eq!(
        declared(&fixture, "kernel"),
        ["helper"],
        "dev-dependencies are not the kernel's"
    );
    let direct = FIXTURE.replace(
        r#"{"name": "helper", "kind": null}"#,
        r#"{"name": "tokio", "kind": null}"#,
    );
    let direct: Json = serde_json::from_str(&direct).expect("the fixture is JSON");
    assert_eq!(
        offenders(&declared(&direct, "kernel"), FORBIDDEN),
        ["tokio"]
    );
    let real = declared(&metadata(), "gatter-core");
    assert_eq!(
        offenders(&real, &["serde-saphyr"]),
        ["serde-saphyr"],
        "the scan reads gatter-core's own list"
    );
}

#[test]
fn kernel_closures_reach_nothing_forbidden() {
    let metadata = metadata();
    for name in KERNEL_CRATES {
        let closure = closure(&metadata, name);
        let declared = declared(&metadata, name);
        assert!(
            closure.iter().any(|linked| !declared.contains(linked)),
            "{name}'s closure holds only what it declares, so this case does not show the walk goes deeper"
        );
        assert_eq!(
            offenders(&closure, FORBIDDEN),
            Vec::<String>::new(),
            "{name} links {closure:?}"
        );
    }
}

#[test]
fn the_closure_walk_fails_on_a_transitive_crate() {
    let fixture: Json = serde_json::from_str(FIXTURE).expect("the fixture is JSON");
    assert_eq!(closure(&fixture, "kernel"), ["helper", "tokio"]);
    assert_eq!(
        offenders(&closure(&fixture, "kernel"), FORBIDDEN),
        ["tokio"]
    );
    let metadata = metadata();
    let real = closure(&metadata, "gatter-core");
    assert!(!declared(&metadata, "gatter-core").contains(&"granit-parser".to_owned()));
    assert_eq!(
        offenders(&real, &["granit-parser"]),
        ["granit-parser"],
        "the walk reaches a crate gatter-core does not declare"
    );
}

#[test]
fn kernel_sources_name_no_io_module() {
    for name in KERNEL_CRATES {
        let dir = workspace_root().join("crates").join(name).join("src");
        assert_eq!(
            scan(&dir),
            Vec::<String>::new(),
            "{name} names an IO module of std"
        );
    }
}

#[test]
fn the_source_scan_fails_on_each_io_module() {
    let cases = [
        ("use std::fs;", "std::fs"),
        ("let s = std::net::TcpStream::connect(a);", "std::net"),
        ("let t = ::std::time::Instant::now();", "std::time"),
        ("use std::env as environment;", "std::env"),
        (
            "use std::{collections::BTreeMap, process::Command};",
            "std::process",
        ),
        ("use std::{io::{self, Read}, thread};", "std::thread"),
    ];
    for (source, module) in cases {
        assert_eq!(io_uses(source), [module], "{source}");
    }
    assert_eq!(
        io_uses("use std::collections::BTreeMap; use core::time::Duration; mystd::fs"),
        Vec::<String>::new()
    );
    let own = scan(&workspace_root().join("crates/gatter-core/tests"));
    assert!(
        own.iter()
            .any(|found| found.ends_with("boundary.rs: std::fs")),
        "the scan reads files: {own:?}"
    );
}
