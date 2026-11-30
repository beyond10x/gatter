//! Numbers of KPIs (`spec/meta/documents.yaml`, shape `number`; rule `kpi`): finite IEEE 754
//! binary64 values, read from a YAML integer or decimal and printed as an integer or a plain
//! decimal.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, Visitor};
use serde::{Serialize, Serializer};

/// 2^53: below it in absolute value every integer is exact in binary64, and an integral number
/// prints as an integer (rule `kpi`).
const EXACT_INTEGERS: f64 = 9_007_199_254_740_992.0;

/// A finite binary64 value. Two numbers are equal when they are equal as binary64 (`0` and a
/// negative zero included), whatever their spelling in a document.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Number(f64);

impl Eq for Number {}

impl Number {
    /// `value` as a number; `None` when it is not finite.
    pub fn new(value: f64) -> Option<Self> {
        value.is_finite().then_some(Self(value))
    }

    /// The value.
    pub fn get(self) -> f64 {
        self.0
    }

    /// The integer the number prints as, when it is integral and below 2^53 in absolute value.
    fn integer(self) -> Option<i64> {
        let value = self.0;
        if value.fract() == 0.0 && value.abs() < EXACT_INTEGERS {
            // Exact: an integral binary64 below 2^53 in absolute value fits an i64.
            Some(value as i64)
        } else {
            None
        }
    }
}

/// Rule `kpi`: an integer when the number is integral and below 2^53 in absolute value (`5`,
/// and `0` for a negative zero), otherwise the shortest decimal that reads back as the same
/// binary64, in plain notation with no exponent (`0.7998046875`).
impl fmt::Display for Number {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.integer() {
            Some(integer) => write!(formatter, "{integer}"),
            None => write!(formatter, "{}", self.0),
        }
    }
}

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.integer() {
            Some(integer) => serializer.serialize_i64(integer),
            None => serializer.serialize_f64(self.0),
        }
    }
}

/// Shape `number`: only a plain YAML integer or decimal. The value is read as written, so a
/// quoted scalar arrives as a string, which [`NumberVisitor`] refuses whatever it spells; a
/// request for a binary64 would let the reader parse `'2'` as 2.
impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NumberVisitor)
    }
}

struct NumberVisitor;

impl NumberVisitor {
    fn finite<E: de::Error>(value: f64) -> Result<Number, E> {
        Number::new(value).ok_or_else(|| {
            E::custom(format!(
                "`{value}` is no number here: a number is finite and fits a binary64"
            ))
        })
    }
}

impl Visitor<'_> for NumberVisitor {
    type Value = Number;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a finite YAML integer or decimal, written plain")
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Number, E> {
        Self::finite(value as f64)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Number, E> {
        Self::finite(value as f64)
    }

    fn visit_i128<E: de::Error>(self, value: i128) -> Result<Number, E> {
        Self::finite(value as f64)
    }

    fn visit_u128<E: de::Error>(self, value: u128) -> Result<Number, E> {
        Self::finite(value as f64)
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Number, E> {
        Self::finite(value)
    }
}
