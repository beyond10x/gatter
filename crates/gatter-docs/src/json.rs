//! Writing a data file: pretty JSON, two spaces, keys in the order of their struct, one newline at
//! the end, so the same data always give the same bytes.

use serde::Serialize;

/// `value` as the text of a data file.
pub fn pretty<T: Serialize>(value: &T) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("cannot write JSON: {error}"))?;
    text.push('\n');
    Ok(text)
}
