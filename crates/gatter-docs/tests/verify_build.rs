//! `gatter-docs verify-build` over a fixture: a repository root with three data files and a build
//! directory whose page of the example `confirm` mounts them.

use std::fs;
use std::path::{Path, PathBuf};

use gatter_docs::verify::{mounts_in, verify_build};

use crate::support::{gatter_docs, scratch, stderr};

const ANIMATIONS: [&str; 3] = ["circuit", "explore", "search"];
const PAGE: &str = "docs/examples/confirm.html";

fn mount(animation: &str) -> String {
    mount_drawing(animation, "<rect x=10 y=10 width=100 height=40 />")
}

fn mount_drawing(animation: &str, drawing: &str) -> String {
    format!(
        "<figure class=\"gatter-animation\" data-gatter-animation=\"{animation}\" \
         data-src=\"data/examples/confirm/{animation}.json\"><svg width=200 height=100 \
         viewBox=\"0 0 200 100\">{drawing}</svg></figure>"
    )
}

/// The fixture `name`: its root and its build directory, every file in place.
fn fixture(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    let root = dir.join("root");
    let build = dir.join("build");
    for animation in ANIMATIONS {
        let text = format!("{{\"format\": \"{animation}\"}}\n");
        write(
            &root,
            &format!("website/data/examples/confirm/{animation}.json"),
            &text,
        );
        write(
            &build,
            &format!("data/examples/confirm/{animation}.json"),
            &text,
        );
    }
    let body: String = ANIMATIONS
        .iter()
        .map(|animation| mount(animation))
        .collect();
    write(&build, PAGE, &format!("<html><body>{body}</body></html>"));
    write(
        &build,
        "index.html",
        "<html><body>no animation</body></html>",
    );
    (root, build)
}

fn write(base: &Path, path: &str, text: &str) {
    let file = base.join(path);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    }
    fs::write(&file, text).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
}

fn problems(root: &Path, build: &Path) -> Vec<String> {
    verify_build(root, build).err().unwrap_or_default()
}

#[test]
fn a_build_that_mounts_the_three_animations_passes() {
    let (root, build) = fixture("verify-passes");
    let mounts = verify_build(&root, &build).unwrap_or_else(|problems| panic!("{problems:?}"));
    let animations: Vec<&str> = mounts
        .iter()
        .map(|mount| mount.animation.as_str())
        .collect();
    assert_eq!(animations, ANIMATIONS);
}

#[test]
fn a_removed_mount_fails() {
    let (root, build) = fixture("verify-no-mount");
    let body = format!("{}{}", mount("circuit"), mount("search"));
    write(&build, PAGE, &format!("<html><body>{body}</body></html>"));
    assert_eq!(
        problems(&root, &build),
        [format!(
            "{PAGE} mounts no `explore` animation over data/examples/confirm/explore.json"
        )]
    );
}

#[test]
fn a_removed_data_file_fails() {
    let (root, build) = fixture("verify-no-data");
    fs::remove_file(build.join("data/examples/confirm/search.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        problems(&root, &build),
        [format!(
            "{PAGE}: the `search` animation names data/examples/confirm/search.json, \
             which the build does not hold"
        )]
    );
}

#[test]
fn a_data_file_that_differs_from_the_generated_one_fails() {
    let (root, build) = fixture("verify-differs");
    write(&build, "data/examples/confirm/circuit.json", "{}\n");
    assert_eq!(
        problems(&root, &build),
        [format!(
            "{PAGE}: the build's data/examples/confirm/circuit.json differs from \
             website/data/examples/confirm/circuit.json"
        )]
    );
}

#[test]
fn a_build_without_the_example_page_fails() {
    let (root, build) = fixture("verify-no-page");
    fs::remove_file(build.join(PAGE)).unwrap_or_else(|error| panic!("{error}"));
    let found = problems(&root, &build);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("no page of the example `confirm`"),
        "{found:?}"
    );
}

#[test]
fn the_binary_exits_1_naming_the_problem() {
    let (root, build) = fixture("verify-binary");
    fs::remove_file(build.join("data/examples/confirm/explore.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let root = root.display().to_string();
    let build = build.display().to_string();
    let output = gatter_docs(&["verify-build", &build, "--root", &root]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("explore.json, which the build does not hold"));
}

/// The problems `verify_build` finds when the circuit of the fixture draws `drawing`.
fn circuit_drawing(name: &str, drawing: &str) -> Vec<String> {
    let (root, build) = fixture(name);
    let body = format!(
        "{}{}{}",
        mount_drawing("circuit", drawing),
        mount("explore"),
        mount("search")
    );
    write(&build, PAGE, &format!("<html><body>{body}</body></html>"));
    problems(&root, &build)
}

#[test]
fn a_drawing_inside_its_view_box_passes() {
    let drawing = "<defs><marker viewBox=\"0 0 10 10\"><rect x=900 y=0 width=1 height=1 />\
                   </marker></defs><rect x=0 y=0 width=200 height=100 /><circle cx=196 cy=50 r=4 />\
                   <text x=10 y=20>req<!-- --> = <tspan>false</tspan></text>\
                   <text x=190 y=90 text-anchor=end>a &amp; b</text>";
    assert_eq!(
        circuit_drawing("verify-drawing-inside", drawing),
        [] as [String; 0]
    );
}

#[test]
fn a_box_past_the_view_box_fails() {
    let found = circuit_drawing(
        "verify-drawing-box",
        "<rect x=150 y=10 width=60 height=20 />",
    );
    assert_eq!(
        found,
        [format!(
            "{PAGE}: the `circuit` animation draws a rect at x 150 to 210, y 10 to 30, \
             outside its view box x 0 to 200, y 0 to 100"
        )]
    );
}

#[test]
fn a_label_past_the_view_box_fails() {
    // 12 characters at 6.6 px from x 130 reach x 209.2.
    let found = circuit_drawing(
        "verify-drawing-label",
        "<text x=130 y=50>fire = <tspan>false</tspan></text><circle cx=5 cy=50 r=6 />",
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].contains("draws a text `fire = false` at x 130 to 209.2"),
        "{found:?}"
    );
    assert!(
        found[1].contains("draws a circle at x -1 to 11"),
        "{found:?}"
    );
}

#[test]
fn a_circuit_without_a_view_box_fails() {
    let found = circuit_drawing("verify-drawing-none", "");
    assert!(found.is_empty(), "{found:?}");
    let (root, build) = fixture("verify-drawing-no-svg");
    let body = format!(
        "<figure data-gatter-animation=circuit data-src=data/examples/confirm/circuit.json>\
         </figure>{}{}",
        mount("explore"),
        mount("search")
    );
    write(&build, PAGE, &format!("<html><body>{body}</body></html>"));
    assert_eq!(
        problems(&root, &build),
        [format!(
            "{PAGE}: the `circuit` animation has no svg with a view box"
        )]
    );
}

#[test]
fn a_mount_is_read_from_its_start_tag() {
    let html = "<div><figure data-gatter-animation=\"explore\" class=\"x\" \
                data-src=\"data/a&amp;b.json\">x</figure><p>data-gatter-animation</p></div>";
    let mounts = mounts_in("p.html", html);
    assert_eq!(mounts.len(), 1);
    assert_eq!(mounts[0].animation, "explore");
    assert_eq!(mounts[0].src.as_deref(), Some("data/a&b.json"));
}

#[test]
fn a_mount_is_read_from_a_minified_start_tag() {
    let html = "<figure class=\"gatter-animation gatter-circuit\" data-gatter-animation=circuit \
                data-src=data/examples/confirm/circuit.json aria-label=\"The circuit\">\
                <figure data-gatter-animation='search' data-src='data/s.json'>\
                <figure data-gatter-animation=explore data-src=data/e.json>";
    let mounts = mounts_in("p.html", html);
    let read: Vec<(&str, Option<&str>)> = mounts
        .iter()
        .map(|mount| (mount.animation.as_str(), mount.src.as_deref()))
        .collect();
    assert_eq!(
        read,
        [
            ("circuit", Some("data/examples/confirm/circuit.json")),
            ("search", Some("data/s.json")),
            ("explore", Some("data/e.json")),
        ]
    );
}
