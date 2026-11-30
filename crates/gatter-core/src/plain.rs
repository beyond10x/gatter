//! The leaves `integer` and `boolean` of `spec/meta/documents.yaml`, read plain: a quoted value
//! is never one of them (shape `number`). A value is read as written, so a quoted scalar
//! arrives as a string, which these visitors refuse whatever it spells; a request for an
//! integer or a boolean would let the YAML reader parse `'4'` as 4 and `"true"` as true.
//! Used through `#[serde(deserialize_with = ...)]` on every integer and boolean key.

use std::fmt;

use serde::de::{self, Deserializer, Visitor};

/// A plain YAML integer that fits `T`.
pub(crate) fn integer<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: TryFrom<i128>,
{
    let value = deserializer.deserialize_any(IntegerVisitor)?;
    T::try_from(value).map_err(|_| {
        de::Error::custom(format!(
            "`{value}` is out of the range of integers this key holds"
        ))
    })
}

/// [`integer`] for a key that may be left out.
pub(crate) fn option_integer<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: TryFrom<i128>,
{
    integer(deserializer).map(Some)
}

/// A plain YAML `true` or `false`.
pub(crate) fn boolean<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    deserializer.deserialize_any(BooleanVisitor)
}

struct IntegerVisitor;

impl Visitor<'_> for IntegerVisitor {
    type Value = i128;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML integer, written plain")
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<i128, E> {
        Ok(i128::from(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<i128, E> {
        Ok(i128::from(value))
    }

    fn visit_i128<E: de::Error>(self, value: i128) -> Result<i128, E> {
        Ok(value)
    }

    fn visit_u128<E: de::Error>(self, value: u128) -> Result<i128, E> {
        i128::try_from(value)
            .map_err(|_| E::custom(format!("`{value}` is out of the range of integers")))
    }
}

struct BooleanVisitor;

impl Visitor<'_> for BooleanVisitor {
    type Value = bool;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("`true` or `false`, written plain")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<bool, E> {
        Ok(value)
    }
}
