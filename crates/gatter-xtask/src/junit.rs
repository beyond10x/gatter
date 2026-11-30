//! nextest's JUnit report (`target/nextest/<profile>/junit.xml`): each test's time and outcome.
//!
//! A reader of the elements nextest writes, not of XML in general: `<testcase>` with its `name`,
//! `classname` and `time` attributes, and a `<failure>` or `<error>` child whose `type` names a
//! timeout when nextest killed the test.

/// How a test ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    /// Killed by the profile's `slow-timeout`.
    TimedOut,
}

/// One test of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    /// The test binary, as nextest names it (`gatter-xtask::main`).
    pub binary: String,
    pub name: String,
    pub time_ms: u64,
    pub outcome: Outcome,
}

/// Every `<testcase>` of the report, in its order.
pub fn parse(xml: &str) -> Vec<TestCase> {
    let mut cases = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<testcase") {
        rest = &rest[start + "<testcase".len()..];
        let Some(tag_end) = rest.find('>') else { break };
        let attributes = &rest[..tag_end];
        let self_closing = attributes.ends_with('/');
        rest = &rest[tag_end + 1..];
        let body = if self_closing {
            ""
        } else {
            let end = rest.find("</testcase>").unwrap_or(rest.len());
            let body = &rest[..end];
            rest = &rest[end..];
            body
        };
        let time_ms = attribute(attributes, "time")
            .and_then(|t| t.parse::<f64>().ok())
            .map_or(0, |seconds| (seconds * 1000.0).round() as u64);
        cases.push(TestCase {
            binary: attribute(attributes, "classname").unwrap_or_default(),
            name: attribute(attributes, "name").unwrap_or_default(),
            time_ms,
            outcome: outcome(body),
        });
    }
    cases
}

fn outcome(body: &str) -> Outcome {
    for element in ["<failure", "<error"] {
        if let Some(at) = body.find(element) {
            let tag = &body[at + element.len()..];
            let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
            let kind = attribute(tag, "type").unwrap_or_default();
            return if kind.contains("timeout") {
                Outcome::TimedOut
            } else {
                Outcome::Failed
            };
        }
    }
    Outcome::Passed
}

/// The unescaped value of `name="…"` among the attributes of one tag.
fn attribute(attributes: &str, name: &str) -> Option<String> {
    let mut rest = attributes;
    let needle = format!("{name}=\"");
    loop {
        let at = rest.find(&needle)?;
        let preceded_by_space = at == 0 || rest[..at].ends_with(|c: char| c.is_ascii_whitespace());
        rest = &rest[at + needle.len()..];
        if preceded_by_space {
            let end = rest.find('"')?;
            return Some(unescape(&rest[..end]));
        }
    }
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The `n` slowest tests, slowest first.
pub fn slowest(cases: &[TestCase], n: usize) -> Vec<&TestCase> {
    let mut sorted: Vec<&TestCase> = cases.iter().collect();
    sorted.sort_by(|a, b| b.time_ms.cmp(&a.time_ms).then_with(|| a.name.cmp(&b.name)));
    sorted.truncate(n);
    sorted
}

/// A heading and one line per test of the `n` slowest: time, binary, name.
pub fn format_slowest(cases: &[TestCase], n: usize) -> String {
    if cases.is_empty() {
        return "slowest tests: no test ran\n".to_string();
    }
    let shown = slowest(cases, n);
    let mut text = format!("the {} slowest tests:\n", shown.len());
    for case in shown {
        let mark = match case.outcome {
            Outcome::Passed => "",
            Outcome::Failed => " FAILED",
            Outcome::TimedOut => " TIMED OUT",
        };
        text.push_str(&format!(
            "  {:>4}.{:03} s{mark}  {} {}\n",
            case.time_ms / 1000,
            case.time_ms % 1000,
            case.binary,
            case.name
        ));
    }
    text
}
