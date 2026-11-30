//! Names: of kinds, ports, parameters, instances, scenarios, properties, points, states and enum
//! variants (`spec/meta/documents.yaml`, shape `name`).

use std::borrow::Borrow;
use std::fmt;

use serde::{Deserialize, Serialize};

/// A name as a `gatter/1` document spells it: a lower-case ASCII letter, then lower-case
/// letters, digits, `_` and `-`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

impl Name {
    /// Checks `text` against the name shape.
    pub fn new(text: impl Into<String>) -> Result<Self, String> {
        let text = text.into();
        let mut chars = text.chars();
        let first_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase());
        let rest_ok =
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
        if first_ok && rest_ok {
            Ok(Self(text))
        } else {
            Err(format!(
                "`{text}` is not a name: a lower-case letter, then lower-case letters, digits, `_` and `-`"
            ))
        }
    }

    /// A name the kernel itself declares; its spelling is checked by the conformance tests
    /// against `spec/atoms/`.
    pub(crate) fn kernel(text: &'static str) -> Self {
        Self(text.to_owned())
    }

    /// The name's text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Name {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}
