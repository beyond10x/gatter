//! `gatter-docs verify-build <dir>`: the built site mounts the animations over the generated
//! data.
//!
//! An animation renders as an element with `data-gatter-animation="<name>"` and
//! `data-src="<path>"`, the path of its data file below the site root (`data/examples/…`).
//! The page of the showcase example must mount `circuit`, `explore` and `search`, and every
//! mount on every page must name a file the build holds byte for byte as `website/<path>`. The
//! drawing of every `circuit` and `explore` mount stays inside its view box ([`crate::drawing`]).

use std::fs;
use std::path::{Path, PathBuf};

use crate::site::SHOWCASE;

/// The animations the showcase page mounts.
pub const SHOWCASE_ANIMATIONS: [&str; 3] = ["circuit", "explore", "search"];

/// One mount found in a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    /// The page, below the build directory.
    pub page: String,
    /// The value of `data-gatter-animation`.
    pub animation: String,
    /// The value of `data-src`, when there is one.
    pub src: Option<String>,
}

/// The mounts the build at `build` holds, checked against the data under `root`; `Err` lists
/// every problem.
pub fn verify_build(root: &Path, build: &Path) -> Result<Vec<Mount>, Vec<String>> {
    let mut problems = Vec::new();
    let pages = match html_files(build) {
        Ok(pages) => pages,
        Err(error) => return Err(vec![error]),
    };
    let mut mounts = Vec::new();
    for page in &pages {
        let text = match fs::read_to_string(build.join(page)) {
            Ok(text) => text,
            Err(error) => {
                problems.push(format!("cannot read {page}: {error}"));
                continue;
            }
        };
        mounts.extend(mounts_in(page, &text));
        problems.extend(crate::drawing::page_problems(page, &text));
    }
    let showcase = [
        format!("docs/examples/{SHOWCASE}.html"),
        format!("docs/examples/{SHOWCASE}/index.html"),
    ];
    match showcase.iter().find(|page| pages.contains(page)) {
        None => problems.push(format!(
            "the build has no page of the example `{SHOWCASE}` ({})",
            showcase.join(" or ")
        )),
        Some(page) => {
            for animation in SHOWCASE_ANIMATIONS {
                let src = format!("data/examples/{SHOWCASE}/{animation}.json");
                let mounted = mounts.iter().any(|mount| {
                    &mount.page == page
                        && mount.animation == animation
                        && mount.src.as_deref() == Some(src.as_str())
                });
                if !mounted {
                    problems.push(format!(
                        "{page} mounts no `{animation}` animation over {src}"
                    ));
                }
            }
        }
    }
    for mount in &mounts {
        let Some(src) = &mount.src else {
            problems.push(format!(
                "{}: the `{}` animation names no data-src",
                mount.page, mount.animation
            ));
            continue;
        };
        if !src.starts_with("data/") || src.contains("..") {
            problems.push(format!(
                "{}: the `{}` animation names {src}, which is no file under data/",
                mount.page, mount.animation
            ));
            continue;
        }
        let built = fs::read(build.join(src));
        let generated = fs::read(root.join("website").join(src));
        match (built, generated) {
            (Ok(built), Ok(generated)) if built == generated => {}
            (Ok(_), Ok(_)) => problems.push(format!(
                "{}: the build's {src} differs from website/{src}",
                mount.page
            )),
            (Err(_), _) => problems.push(format!(
                "{}: the `{}` animation names {src}, which the build does not hold",
                mount.page, mount.animation
            )),
            (_, Err(_)) => problems.push(format!(
                "{}: the `{}` animation names {src}, which website/{src} is not",
                mount.page, mount.animation
            )),
        }
    }
    if problems.is_empty() {
        Ok(mounts)
    } else {
        Err(problems)
    }
}

/// The mounts in the HTML `text` of `page`, in document order. An attribute value may be in
/// double quotes, in single quotes or bare, as a minifier writes it.
pub fn mounts_in(page: &str, text: &str) -> Vec<Mount> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(" data-gatter-animation=") {
        let tag_start = rest[..at].rfind('<').unwrap_or(0);
        let tag_end = rest[at..].find('>').map_or(rest.len(), |end| at + end);
        let tag = &rest[tag_start..tag_end];
        if let Some(animation) = attribute(tag, "data-gatter-animation") {
            found.push(Mount {
                page: page.to_owned(),
                animation,
                src: attribute(tag, "data-src"),
            });
        }
        rest = &rest[tag_end.max(at + 1)..];
    }
    found
}

/// The value of the attribute `name` in the start tag `tag`: `name="value"`, `name='value'` or
/// `name=value`, a bare value ending at white space or the end of the tag.
pub(crate) fn attribute(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=");
    let start = tag.find(&key)? + key.len();
    let value = &tag[start..];
    let raw = match value.chars().next()? {
        quote @ ('"' | '\'') => {
            let inner = &value[1..];
            &inner[..inner.find(quote)?]
        }
        _ => {
            let end = value
                .find(|c: char| c.is_ascii_whitespace() || c == '>')
                .unwrap_or(value.len());
            value[..end].trim_end_matches('/')
        }
    };
    Some(unescape(raw))
}

pub(crate) fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Every `.html` file below `build`, by its path below it, `/` between the parts.
fn html_files(build: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut pending: Vec<PathBuf> = vec![PathBuf::new()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(build.join(&dir))
            .map_err(|error| format!("cannot list the build directory: {error}"))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("cannot list the build directory: {error}"))?;
            let path = dir.join(entry.file_name());
            let kind = entry
                .file_type()
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            if kind.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "html")
            {
                let parts: Vec<String> = path
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                found.push(parts.join("/"));
            }
        }
    }
    found.sort();
    Ok(found)
}
