//! The IO-free boundary (design § 2 G1, § 8): no kernel crate depends, directly or through
//! another crate, on a crate that does IO, reads a clock or a randomness source, or starts
//! threads, and no IO feature of a crate it links is on; and no kernel source names a `std`
//! module outside an allow-list of pure modules, renames `std`, or spells a standard-stream
//! macro or a hashed collection seeded from the operating system.
//!
//! Each half has a positive control: the same function run on input that must fail it does.
//! The dependency halves read `cargo metadata`, which cargo computes, not this file.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value as Json;

/// The kernel crates. A new kernel crate (`gatter-explore`, `gatter-variant`) is one more line.
const KERNEL_CRATES: &[&str] = &[
    "gatter-core",
    "gatter-explore",
    "gatter-variant",
    "gatter-modelspec",
];

/// The forbidden crates a kernel crate links that it cannot drop, each list exact, with the
/// reason. `gatter-modelspec` links modelspec 0.28.0, whose `modelspec-core` depends on `uuid`
/// with its `v4` feature (a random device id), which links `getrandom` and through it `libc`.
/// No gatter source calls it: the boundary holds in the sources and features of the crate, and
/// the exception ends when modelspec puts `v4` behind a feature.
const LINKED_BY_A_PINNED_DEPENDENCY: &[(&str, &[&str])] =
    &[("gatter-modelspec", &["getrandom", "libc"])];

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

/// Features that make a linked crate do IO, as (crate, feature); `*` stands for any crate.
const FORBIDDEN_FEATURES: &[(&str, &str)] = &[
    ("serde-saphyr", "include_fs"),
    ("serde-saphyr", "figment"),
    ("serde-saphyr", "figment2"),
    ("serde-saphyr", "miette"),
    ("granit-parser", "debug_prints"),
    ("*", "fs"),
    ("*", "net"),
    ("*", "process"),
    ("*", "io-std"),
    ("*", "rt"),
    ("*", "clock"),
    ("*", "getrandom"),
    ("*", "os_rng"),
];

/// The only `std` modules a kernel source may name. None of them reaches a file, socket,
/// standard stream, clock, environment, process, thread or randomness source. Every other use
/// of `std` is refused: another module (`std::io`, `std::os`, `std::fs`, ...), a glob
/// (`std::*`), a rename (`use std as s`, `extern crate std as s`) or `std` alone, so a rename
/// cannot hide a path behind another name.
const PURE_STD: &[&str] = &[
    "any",
    "array",
    "borrow",
    "boxed",
    "char",
    "clone",
    "cmp",
    "collections",
    "convert",
    "default",
    "error",
    "fmt",
    "hash",
    "iter",
    "marker",
    "mem",
    "num",
    "ops",
    "option",
    "rc",
    "result",
    "slice",
    "str",
    "string",
    "vec",
];

/// Names a kernel source may not spell even inside an allowed module: the standard-stream
/// macros, and the hashed collections, which seed themselves from the operating system's
/// randomness.
const FORBIDDEN_NAMES: &[&str] = &[
    "print!",
    "println!",
    "eprint!",
    "eprintln!",
    "dbg!",
    "HashMap",
    "HashSet",
    "RandomState",
];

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

fn resolved<'a>(metadata: &'a Json, id: &str) -> &'a Json {
    metadata
        .get("resolve")
        .map_or(&[][..], |resolve| array(resolve, "nodes"))
        .iter()
        .find(|node| text(node, "id") == id)
        .unwrap_or_else(|| panic!("{id} is not resolved"))
}

fn package_name(metadata: &Json, id: &str) -> String {
    array(metadata, "packages")
        .iter()
        .find(|package| text(package, "id") == id)
        .map(|package| text(package, "name").to_owned())
        .unwrap_or_else(|| panic!("{id} is no package"))
}

/// Every crate cargo resolves into `name`'s build through normal and build edges, without
/// `name` itself.
fn closure(metadata: &Json, name: &str) -> Vec<String> {
    let mut names: Vec<String> = closure_ids(metadata, name)
        .iter()
        .map(|id| package_name(metadata, id))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Every feature cargo turns on in a crate of `name`'s closure, as (crate, feature).
fn closure_features(metadata: &Json, name: &str) -> Vec<(String, String)> {
    closure_ids(metadata, name)
        .iter()
        .flat_map(|id| {
            let crate_name = package_name(metadata, id);
            array(resolved(metadata, id), "features")
                .iter()
                .filter_map(Json::as_str)
                .map(move |feature| (crate_name.clone(), feature.to_owned()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The features of `features` that `forbidden` names; `*` in `forbidden` stands for any crate.
fn feature_offenders(
    features: &[(String, String)],
    forbidden: &[(&str, &str)],
) -> Vec<(String, String)> {
    features
        .iter()
        .filter(|(crate_name, feature)| {
            forbidden
                .iter()
                .any(|(owner, banned)| (*owner == "*" || owner == crate_name) && banned == feature)
        })
        .cloned()
        .collect()
}

/// The package ids of `name`'s closure through normal and build edges, without `name`.
fn closure_ids(metadata: &Json, name: &str) -> Vec<String> {
    let root = text(package(metadata, name), "id").to_owned();
    let mut seen = vec![root.clone()];
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let node = resolved(metadata, &id);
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
    seen.split_off(1)
}

fn offenders(names: &[String], forbidden: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|name| forbidden.contains(&name.as_str()))
        .cloned()
        .collect()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Every place in `text` where `word` stands as a whole word, with the text after it.
fn whole_words<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    text.match_indices(word).filter_map(move |(index, _)| {
        let before = text[..index].chars().next_back();
        let after = &text[index + word.len()..];
        let word_ends = word.ends_with('!') || !after.chars().next().is_some_and(is_word);
        (!before.is_some_and(is_word) && word_ends).then_some(after)
    })
}

/// The only paths into modelspec a kernel source may name: each item `gatter-modelspec` uses
/// today, by its full path. modelspec's crates link no forbidden crate of their own beyond
/// `LINKED_BY_A_PINNED_DEPENDENCY`, yet some of their public functions open files themselves
/// (`train::checkpoint::read` and `write`, `train::data`, `dataset`), so the boundary of
/// `gatter-modelspec` is this list: the compiler (`compile`, its diagnostics), the lowering's
/// syntax tree (`hir`), the tensor program (`ir::tensor`), the CPU interpreter (`cpu`) and the
/// types of a checkpoint the host read (`Checkpoint`, `CheckpointError`; their methods do no
/// IO at 0.28.0). A module is no item: naming one (`modelspec_runtime::train::checkpoint`, a
/// glob, `self`, the crate alone or renamed) would reach every function in it, so it is
/// refused, and so is any other crate whose name starts with `modelspec_`.
const MODELSPEC_ITEMS: &[&str] = &[
    "modelspec_core::compile::CompiledTraining",
    "modelspec_core::compile::FunctionError",
    "modelspec_core::compile::compile_hir",
    "modelspec_core::compile::compile_inference",
    "modelspec_core::compile::compile_training",
    "modelspec_core::diag::Diagnostic",
    "modelspec_core::hir::HirExpr",
    "modelspec_core::hir::HirExprKind",
    "modelspec_core::hir::HirFunction",
    "modelspec_core::ir::tensor::ParamId",
    "modelspec_core::ir::tensor::TensorOp",
    "modelspec_core::ir::tensor::TensorProgram",
    "modelspec_runtime::cpu::HostTensor",
    "modelspec_runtime::cpu::evaluate_with_ids",
    "modelspec_runtime::train::checkpoint::Checkpoint",
    "modelspec_runtime::train::checkpoint::CheckpointError",
];

/// Every path into a crate whose name starts with `modelspec_` that `source` names, a `use`
/// group expanded into one full path per item it names (`self` names the group's module, `*`
/// stays `*`). A rename after `as` is not part of the path.
fn modelspec_paths(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (index, _) in source.match_indices("modelspec_") {
        if source[..index].chars().next_back().is_some_and(is_word) {
            continue;
        }
        let rest = &source[index..];
        let crate_name: String = rest.chars().take_while(|c| is_word(*c)).collect();
        use_tree(&crate_name, &rest[crate_name.len()..], &mut found);
    }
    found
}

/// The full paths of the use tree after `prefix`, written at the start of `rest`: nothing more
/// (`prefix` itself), `::` and a name, `::*`, or `::{...}` with its items.
fn use_tree(prefix: &str, rest: &str, found: &mut Vec<String>) {
    let Some(after) = rest.trim_start().strip_prefix("::") else {
        found.push(prefix.to_owned());
        return;
    };
    let after = after.trim_start();
    if let Some(group) = after.strip_prefix('{') {
        for item in top_level_items(group) {
            let item = item.trim_start();
            if item.is_empty() {
                continue;
            }
            let head: String = item.chars().take_while(|c| is_word(*c)).collect();
            match head.as_str() {
                "" => found.push(format!("{prefix}::{}", item.chars().next().unwrap_or(' '))),
                "self" => found.push(prefix.to_owned()),
                _ => use_tree(&format!("{prefix}::{head}"), &item[head.len()..], found),
            }
        }
        return;
    }
    let head: String = after.chars().take_while(|c| is_word(*c)).collect();
    if head.is_empty() {
        found.push(format!("{prefix}::{}", after.chars().next().unwrap_or(' ')));
    } else if head == "self" {
        found.push(prefix.to_owned());
    } else {
        use_tree(&format!("{prefix}::{head}"), &after[head.len()..], found);
    }
}

/// Every use of `std` outside `PURE_STD`, every name of `FORBIDDEN_NAMES` and every path into
/// modelspec outside `MODELSPEC_ITEMS` in `source`.
pub(crate) fn io_uses(source: &str) -> Vec<String> {
    let mut found: Vec<String> = modelspec_paths(source)
        .into_iter()
        .filter(|path| !MODELSPEC_ITEMS.contains(&path.as_str()))
        .collect();
    for after in whole_words(source, "std") {
        let Some(path) = after.trim_start().strip_prefix("::") else {
            found.push("std".to_owned());
            continue;
        };
        let path = path.trim_start();
        let items = match path.strip_prefix('{') {
            Some(group) => top_level_items(group),
            None => vec![path],
        };
        for item in items {
            let item = item.trim_start();
            if item.is_empty() {
                continue;
            }
            let head: String = item.chars().take_while(|c| is_word(*c)).collect();
            if head.is_empty() {
                found.push(format!("std::{}", item.chars().next().unwrap_or(' ')));
            } else if !PURE_STD.contains(&head.as_str()) {
                found.push(format!("std::{head}"));
            }
        }
    }
    for name in FORBIDDEN_NAMES {
        found.extend(whole_words(source, name).map(|_| (*name).to_owned()));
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
/// `tester`; `helper` links `tokio` and has its feature `fs` on.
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
    {"id": "h", "features": ["default", "fs"], "deps": [{"name": "tokio", "pkg": "t", "dep_kinds": [{"kind": null, "target": null}]}]},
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
        let pinned: Vec<String> = LINKED_BY_A_PINNED_DEPENDENCY
            .iter()
            .filter(|(crate_name, _)| crate_name == name)
            .flat_map(|(_, linked)| linked.iter().map(|linked| (*linked).to_owned()))
            .collect();
        assert_eq!(
            offenders(&closure, FORBIDDEN),
            pinned,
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
fn kernel_closures_turn_on_no_io_feature() {
    let metadata = metadata();
    for name in KERNEL_CRATES {
        let features = closure_features(&metadata, name);
        assert!(
            !features.is_empty(),
            "{name}'s closure has no feature on, so this case proves nothing"
        );
        assert_eq!(
            feature_offenders(&features, FORBIDDEN_FEATURES),
            Vec::<(String, String)>::new(),
            "{name} links a crate with an IO feature on"
        );
    }
}

#[test]
fn the_feature_check_fails_on_an_io_feature() {
    let pair = |owner: &str, feature: &str| (owner.to_owned(), feature.to_owned());
    let fixture: Json = serde_json::from_str(FIXTURE).expect("the fixture is JSON");
    assert_eq!(
        feature_offenders(&closure_features(&fixture, "kernel"), FORBIDDEN_FEATURES),
        [pair("helper", "fs")]
    );
    let saphyr = FIXTURE
        .replace("\"helper\"", "\"serde-saphyr\"")
        .replace("\"fs\"]", "\"include_fs\"]");
    let saphyr: Json = serde_json::from_str(&saphyr).expect("the fixture is JSON");
    assert_eq!(
        feature_offenders(&closure_features(&saphyr, "kernel"), FORBIDDEN_FEATURES),
        [pair("serde-saphyr", "include_fs")]
    );
    let real = closure_features(&metadata(), "gatter-core");
    assert_eq!(
        feature_offenders(&real, &[("serde-saphyr", "deserialize")]),
        [pair("serde-saphyr", "deserialize")],
        "the check reads the features cargo resolved for gatter-core's closure"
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
        ("use std::*;", "std::*"),
        ("use std as s;", "std"),
        ("extern crate std as s;", "std"),
        ("use std::os::unix::net::UnixStream;", "std::os"),
        (
            "let mut s = String::new(); std::io::stdin().read_line(&mut s);",
            "std::io",
        ),
        ("use std::sync::Arc;", "std::sync"),
        ("println!(\"{x}\");", "println!"),
        ("dbg!(x);", "dbg!"),
        (
            "let m: std::collections::HashMap<u8, u8> = Default::default();",
            "HashMap",
        ),
    ];
    for (source, module) in cases {
        assert_eq!(io_uses(source), [module], "{source}");
    }
    assert_eq!(
        io_uses("use std::{io::{self, Read}, thread};"),
        ["std::io", "std::thread"]
    );
    assert_eq!(
        io_uses(
            "use std::collections::BTreeMap; use std::{fmt, cmp::Ordering,}; \
             use core::time::Duration; mystd::fs; stdin(); my_println!(x);"
        ),
        Vec::<String>::new()
    );
    let own = scan(&workspace_root().join("crates/gatter-core/tests"));
    assert!(
        own.iter()
            .any(|found| found.ends_with("boundary.rs: std::fs")),
        "the scan reads files: {own:?}"
    );
}

/// The allow-list is the items `gatter-modelspec` names today, no more: an item it stops
/// using leaves the list with that change, so the list never admits a path no source needs.
#[test]
fn the_modelspec_items_are_exactly_those_gatter_modelspec_names() {
    let dir = workspace_root().join("crates/gatter-modelspec/src");
    let mut files = Vec::new();
    rust_files(&dir, &mut files);
    let mut named: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(file)
                .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            modelspec_paths(&source)
        })
        .collect();
    named.sort();
    named.dedup();
    let mut listed: Vec<&str> = MODELSPEC_ITEMS.to_vec();
    listed.sort_unstable();
    assert_eq!(named, listed);
}

/// Each path into modelspec off the list is named, whatever form names it: a call, a `use`
/// of an item or of a module, a group, `self`, a glob, the crate alone or renamed, another
/// `modelspec_` crate. The items on the list pass, alone, in a group and renamed.
#[test]
fn the_source_scan_fails_on_each_modelspec_path_off_the_list() {
    let cases = [
        (
            "let c = modelspec_runtime::train::checkpoint::read(path);",
            "modelspec_runtime::train::checkpoint::read",
        ),
        (
            "use modelspec_runtime::train::checkpoint;",
            "modelspec_runtime::train::checkpoint",
        ),
        (
            "use modelspec_runtime::train::checkpoint::{Checkpoint, write};",
            "modelspec_runtime::train::checkpoint::write",
        ),
        (
            "use modelspec_runtime::train::{checkpoint::{self, Checkpoint}};",
            "modelspec_runtime::train::checkpoint",
        ),
        (
            "use modelspec_runtime::train::data::*;",
            "modelspec_runtime::train::data::*",
        ),
        ("use modelspec_runtime as m;", "modelspec_runtime"),
        ("extern crate modelspec_core as c;", "modelspec_core"),
        (
            "let d = ::modelspec_runtime::dataset::corpus::open(p);",
            "modelspec_runtime::dataset::corpus::open",
        ),
        (
            "use modelspec_core::artifact::write_artifact;",
            "modelspec_core::artifact::write_artifact",
        ),
        ("use modelspec_cli::main;", "modelspec_cli::main"),
        (
            "let t = modelspec_runtime::cpu::HostTensor::new(s, d);",
            "modelspec_runtime::cpu::HostTensor::new",
        ),
    ];
    for (source, path) in cases {
        assert_eq!(io_uses(source), [path], "{source}");
    }
    assert_eq!(
        io_uses(
            "use modelspec_core::{compile::{compile_hir, CompiledTraining}, hir::HirExpr}; \
             use modelspec_runtime::cpu::HostTensor as Host; \
             let x: modelspec_core::ir::tensor::TensorProgram = p; gatter_modelspec::lower(n);"
        ),
        Vec::<String>::new()
    );
}

/// A dependency declared under another name (`ms = { package = "modelspec-runtime" }`) would
/// reach modelspec by a path the scan does not know, so no kernel crate renames one.
#[test]
fn kernel_crates_rename_no_dependency() {
    let metadata = metadata();
    for name in KERNEL_CRATES {
        let renamed: Vec<String> = array(package(&metadata, name), "dependencies")
            .iter()
            .filter(|dependency| !text(dependency, "rename").is_empty())
            .map(|dependency| {
                format!(
                    "{} as {}",
                    text(dependency, "name"),
                    text(dependency, "rename")
                )
            })
            .collect();
        assert_eq!(renamed, Vec::<String>::new(), "{name}");
    }
    let fixture = FIXTURE.replace(
        r#"{"name": "helper", "kind": null}"#,
        r#"{"name": "helper", "kind": null, "rename": "h"}"#,
    );
    let fixture: Json = serde_json::from_str(&fixture).expect("the fixture is JSON");
    assert_eq!(
        text(
            &array(package(&fixture, "kernel"), "dependencies")[0],
            "rename"
        ),
        "h",
        "the check reads cargo's `rename`"
    );
}
