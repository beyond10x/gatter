//! The test limit in `.config/nextest.toml`: every profile kills a test at or before 60 s.
//!
//! A reader of the small part of TOML this check needs: table headers and one-line `key = value`
//! entries; the content of a `"""` string is skipped. A `slow-timeout` in any form it does not
//! read is an error, so an unread form never passes the check.

use std::collections::BTreeMap;

/// The longest a test may run before nextest kills it, in milliseconds.
pub const TEST_LIMIT_MS: u64 = 60_000;

/// The time after which a profile's `slow-timeout` kills a test: `period` × `terminate-after`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileLimit {
    pub profile: String,
    pub kill_after_ms: u64,
}

struct Parsed {
    /// Every profile the file names, with the kill time its own table sets, if any.
    profiles: BTreeMap<String, Option<u64>>,
    /// Every `slow-timeout` outside a profile's own table (overrides, scripts), by table.
    others: Vec<(String, u64)>,
}

/// The kill time of every profile that sets one in its own table, sorted by profile name.
pub fn kill_limits(text: &str) -> Result<Vec<ProfileLimit>, String> {
    let parsed = parse(text)?;
    Ok(parsed
        .profiles
        .into_iter()
        .filter_map(|(profile, ms)| {
            ms.map(|kill_after_ms| ProfileLimit {
                profile,
                kill_after_ms,
            })
        })
        .collect())
}

/// The kill time of every profile, or every reason the file breaks the test limit: no `default`
/// profile, a profile without a `slow-timeout` that kills, or a kill time over 60 s in a profile
/// or an override.
pub fn check(text: &str) -> Result<Vec<ProfileLimit>, String> {
    let parsed = parse(text)?;
    let mut errors = Vec::new();
    if !parsed.profiles.contains_key("default") {
        errors.push("no [profile.default]".to_string());
    }
    let mut limits = Vec::new();
    for (profile, ms) in &parsed.profiles {
        match ms {
            None => errors.push(format!(
                "profile {profile}: no slow-timeout with terminate-after in [profile.{profile}]"
            )),
            Some(ms) if *ms > TEST_LIMIT_MS => errors.push(format!(
                "profile {profile}: kills a test after {} s, over the limit of {} s",
                seconds(*ms),
                seconds(TEST_LIMIT_MS)
            )),
            Some(ms) => limits.push(ProfileLimit {
                profile: profile.clone(),
                kill_after_ms: *ms,
            }),
        }
    }
    for (table, ms) in &parsed.others {
        if *ms > TEST_LIMIT_MS {
            errors.push(format!(
                "[{table}]: kills a test after {} s, over the limit of {} s",
                seconds(*ms),
                seconds(TEST_LIMIT_MS)
            ));
        }
    }
    if errors.is_empty() {
        Ok(limits)
    } else {
        Err(errors.join("\n"))
    }
}

fn seconds(ms: u64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

fn parse(text: &str) -> Result<Parsed, String> {
    let mut profiles = BTreeMap::new();
    let mut others = Vec::new();
    let mut table: Vec<String> = Vec::new();
    let mut in_long_string = false;
    for (index, raw) in text.lines().enumerate() {
        let n = index + 1;
        if in_long_string {
            if raw.contains("\"\"\"") {
                in_long_string = false;
            }
            continue;
        }
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            let inner = line.trim_start_matches('[').trim_end_matches(']');
            table = inner
                .split('.')
                .map(|s| s.trim().trim_matches('"').to_string())
                .collect();
            if table.iter().any(|s| s == "slow-timeout") {
                return Err(format!(
                    "line {n}: a slow-timeout table is not read; write it inline"
                ));
            }
            if table.len() >= 2 && table[0] == "profile" {
                profiles.entry(table[1].clone()).or_insert(None);
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {n}: not a `key = value` line: {line}"));
        };
        let (key, value) = (key.trim(), value.trim());
        if value.matches("\"\"\"").count() == 1 {
            in_long_string = true;
        }
        if !key.contains("slow-timeout") {
            continue;
        }
        if key != "slow-timeout" {
            return Err(format!(
                "line {n}: `{key}` is not read; write `slow-timeout = {{ .. }}`"
            ));
        }
        let ms = parse_slow_timeout(value).map_err(|e| format!("line {n}: {e}"))?;
        if table.len() == 2 && table[0] == "profile" {
            profiles.insert(table[1].clone(), Some(ms));
        } else {
            others.push((table.join("."), ms));
        }
    }
    Ok(Parsed { profiles, others })
}

fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..i],
            _ => {}
        }
    }
    line
}

/// `{ period = "30s", terminate-after = 2 }` → 60,000 ms. A bare period never kills a test.
fn parse_slow_timeout(value: &str) -> Result<u64, String> {
    let Some(inner) = value.strip_prefix('{').and_then(|v| v.strip_suffix('}')) else {
        return Err(format!(
            "slow-timeout = {value} never kills a test; write {{ period = .., terminate-after = .. }}"
        ));
    };
    let mut period = None;
    let mut terminate_after = None;
    for entry in inner.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let Some((key, val)) = entry.split_once('=') else {
            return Err(format!("slow-timeout: unreadable entry `{entry}`"));
        };
        let (key, val) = (key.trim(), val.trim());
        match key {
            "period" => period = Some(parse_duration(val.trim_matches('"'))?),
            "terminate-after" => {
                let count: u64 = val
                    .parse()
                    .map_err(|_| format!("terminate-after = {val}: not a count"))?;
                if count == 0 {
                    return Err("terminate-after = 0 never kills a test".to_string());
                }
                terminate_after = Some(count);
            }
            "grace-period" => {
                parse_duration(val.trim_matches('"'))?;
            }
            other => return Err(format!("slow-timeout: `{other}` is not read")),
        }
    }
    let period = period.ok_or("slow-timeout without period")?;
    let count = terminate_after.ok_or("slow-timeout without terminate-after never kills a test")?;
    Ok(period.saturating_mul(count))
}

/// A duration as nextest writes one: `30s`, `1m`, `500ms`, `1m 30s`. In milliseconds.
fn parse_duration(text: &str) -> Result<u64, String> {
    let bad = || format!("`{text}` is not a duration such as 30s or 1m");
    let mut total: u64 = 0;
    let mut rest = text.trim();
    if rest.is_empty() {
        return Err(bad());
    }
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let number: u64 = rest[..digits].parse().map_err(|_| bad())?;
        rest = &rest[digits..];
        let letters = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let unit_ms = match &rest[..letters] {
            "ms" => 1,
            "s" | "sec" | "secs" => 1_000,
            "m" | "min" | "mins" => 60_000,
            "h" => 3_600_000,
            _ => return Err(bad()),
        };
        total = total.saturating_add(number.saturating_mul(unit_ms));
        rest = rest[letters..].trim_start();
    }
    Ok(total)
}
