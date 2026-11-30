//! The drawings of the animations stay inside their view box: every `rect`, `circle` and `text`
//! of the SVG of a `circuit` or `explore` mount lies within the `viewBox`, so no box, pin or label
//! is cut at the frame's edge at any width the SVG scales to.
//!
//! A text's extent is estimated as the components estimate it (`website/src/components/bounds.ts`):
//! [`CHAR`] px a character, [`ASCENT`] above the baseline and [`DESCENT`] below it.

use crate::verify::attribute;

/// The animations whose drawing is checked.
pub const DRAWN: [&str; 2] = ["circuit", "explore"];
/// The width of one character of the SVG text, monospace at 11 px.
pub const CHAR: f64 = 6.6;
/// How far a text reaches above its baseline.
pub const ASCENT: f64 = 11.0;
/// How far a text reaches below its baseline.
pub const DESCENT: f64 = 3.0;
/// Rounding the components may do.
const SLACK: f64 = 0.5;

#[derive(Debug, Clone, Copy)]
struct Extent {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Extent {
    fn holds(&self, other: &Extent) -> bool {
        other.left >= self.left - SLACK
            && other.top >= self.top - SLACK
            && other.right <= self.right + SLACK
            && other.bottom <= self.bottom + SLACK
    }
}

fn number(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded}")
    }
}

impl std::fmt::Display for Extent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "x {} to {}, y {} to {}",
            number(self.left),
            number(self.right),
            number(self.top),
            number(self.bottom)
        )
    }
}

/// The problems of every drawn mount of the HTML `text` of `page`.
pub fn page_problems(page: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find(" data-gatter-animation=") {
        let at = from + found;
        let tag_start = text[..at].rfind('<').unwrap_or(0);
        let tag_end = text[at..].find('>').map_or(text.len(), |end| at + end);
        if let Some(animation) = attribute(&text[tag_start..tag_end], "data-gatter-animation")
            && DRAWN.contains(&animation.as_str())
        {
            problems.extend(drawing_problems(page, &animation, text, tag_end));
        }
        from = at + 1;
    }
    problems
}

/// The problems of the drawing of the mount `animation` whose start tag ends at `at` in `text`.
fn drawing_problems(page: &str, animation: &str, text: &str, at: usize) -> Vec<String> {
    let rest = &text[at..];
    let end = rest.find("</figure>").unwrap_or(rest.len());
    let figure = &rest[..end];
    let Some(svg_at) = figure.find("<svg") else {
        return vec![no_view(page, animation)];
    };
    let svg = &figure[svg_at..];
    let svg = &svg[..svg.find("</svg>").unwrap_or(svg.len())];
    let start = &svg[..svg.find('>').unwrap_or(svg.len())];
    let Some(view) = attribute(start, "viewBox").and_then(|value| view_box(&value)) else {
        return vec![no_view(page, animation)];
    };
    let mut problems = Vec::new();
    for (name, extent) in elements(&svg[start.len()..]) {
        if !view.holds(&extent) {
            problems.push(format!(
                "{page}: the `{animation}` animation draws {name} at {extent}, outside its view box {view}"
            ));
        }
    }
    problems
}

fn no_view(page: &str, animation: &str) -> String {
    format!("{page}: the `{animation}` animation has no svg with a view box")
}

fn view_box(value: &str) -> Option<Extent> {
    let parts: Vec<f64> = value
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [x, y, width, height] = parts[..] else {
        return None;
    };
    Some(Extent {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    })
}

/// Every `rect`, `circle` and `text` of the body of an SVG, outside its `defs`, by its name.
fn elements(body: &str) -> Vec<(String, Extent)> {
    let mut found = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('<') {
        rest = &rest[open..];
        let tag_end = rest.find('>').map_or(rest.len(), |end| end + 1);
        let tag = &rest[..tag_end];
        let name: String = tag[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let number = |key: &str| attribute(tag, key).and_then(|value| value.parse::<f64>().ok());
        match name.as_str() {
            "defs" => {
                rest = &rest[rest.find("</defs>").map_or(rest.len(), |end| end + 7)..];
                continue;
            }
            "rect" => {
                if let (Some(x), Some(y), Some(width), Some(height)) =
                    (number("x"), number("y"), number("width"), number("height"))
                {
                    found.push((
                        "a rect".to_owned(),
                        Extent {
                            left: x,
                            top: y,
                            right: x + width,
                            bottom: y + height,
                        },
                    ));
                }
            }
            "circle" => {
                if let (Some(x), Some(y), Some(r)) = (number("cx"), number("cy"), number("r")) {
                    found.push((
                        "a circle".to_owned(),
                        Extent {
                            left: x - r,
                            top: y - r,
                            right: x + r,
                            bottom: y + r,
                        },
                    ));
                }
            }
            "text" => {
                let close = rest.find("</text>").unwrap_or(rest.len());
                let content = strip_tags(&rest[tag_end.min(close)..close]);
                if let (Some(x), Some(y)) = (number("x"), number("y")) {
                    let width = content.chars().count() as f64 * CHAR;
                    let left = if attribute(tag, "text-anchor").as_deref() == Some("end") {
                        x - width
                    } else {
                        x
                    };
                    found.push((
                        format!("a text `{content}`"),
                        Extent {
                            left,
                            top: y - ASCENT,
                            right: left + width,
                            bottom: y + DESCENT,
                        },
                    ));
                }
                rest = &rest[close..];
                continue;
            }
            _ => {}
        }
        rest = &rest[tag_end.max(1)..];
    }
    found
}

/// The text of `html` with its tags and comments removed and its entities decoded.
fn strip_tags(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        rest = &rest[open..];
        rest = &rest[rest.find('>').map_or(rest.len(), |end| end + 1)..];
    }
    text.push_str(rest);
    crate::verify::unescape(&text)
}
