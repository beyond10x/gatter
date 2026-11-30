//! Instance paths below a composite (rule `nest`): `held`, `t/e/last`.

use std::borrow::Borrow;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::name::Name;

/// An instance's path below the composite that holds it: its name, preceded by the names of
/// the instances of composites it lies inside, joined by `/` (`t/e/last`). It keys a state
/// and a scenario's `next`. A path of one segment is a name, so an exposed input's name is a
/// path too, as a trace tick keys it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Path(String);

impl Path {
    /// Checks `text` against the path shape: one or more names joined by `/`.
    pub fn new(text: impl Into<String>) -> Result<Self, String> {
        let text = text.into();
        for segment in text.split('/') {
            Name::new(segment)
                .map_err(|_| format!("`{text}` is no instance path: names joined by `/`"))?;
        }
        Ok(Self(text))
    }

    /// This path with `name` added below it.
    pub(crate) fn child(&self, name: &Name) -> Self {
        Self(format!("{}/{name}", self.0))
    }

    /// The path's text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<Name> for Path {
    fn from(name: Name) -> Self {
        Self(name.into())
    }
}

impl From<&Name> for Path {
    fn from(name: &Name) -> Self {
        Self(name.to_string())
    }
}

impl TryFrom<String> for Path {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl From<Path> for String {
    fn from(path: Path) -> Self {
        path.0
    }
}

impl fmt::Display for Path {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Borrow<str> for Path {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for Path {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for Path {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// The suffix of the key under which a trace tick gives the answer of an opaque instance.
const ORACLE: &str = ".oracle";

/// A key of an assignment: a path (an atom instance with state, or an exposed input's name in a
/// trace tick), or `<path>.oracle`, the answer an opaque instance took in a trace tick (rule
/// `explore`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TraceKey(String);

impl TraceKey {
    /// Checks `text` against the key shape: a path, or a path followed by `.oracle`.
    pub fn new(text: impl Into<String>) -> Result<Self, String> {
        let text = text.into();
        let path = text.strip_suffix(ORACLE).unwrap_or(&text);
        Path::new(path).map_err(|_| {
            format!("`{text}` is no key: an instance path, or one followed by `{ORACLE}`")
        })?;
        Ok(Self(text))
    }

    /// The key of the answer of the opaque instance at `path`.
    pub fn oracle(path: &Path) -> Self {
        Self(format!("{path}{ORACLE}"))
    }

    /// The key's text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<Path> for TraceKey {
    fn from(path: Path) -> Self {
        Self(path.0)
    }
}

impl From<&Path> for TraceKey {
    fn from(path: &Path) -> Self {
        Self(path.0.clone())
    }
}

impl From<Name> for TraceKey {
    fn from(name: Name) -> Self {
        Self(name.into())
    }
}

impl From<&Name> for TraceKey {
    fn from(name: &Name) -> Self {
        Self(name.to_string())
    }
}

impl TryFrom<String> for TraceKey {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl From<TraceKey> for String {
    fn from(key: TraceKey) -> Self {
        key.0
    }
}

impl fmt::Display for TraceKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Borrow<str> for TraceKey {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for TraceKey {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for TraceKey {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}
