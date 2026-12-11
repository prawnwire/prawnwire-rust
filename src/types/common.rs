//! Small types several parts of the API share.

use std::time::SystemTime;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::encode::iso_utc;

/// A day, or a date and time, for a filter or a `since` argument.
///
/// A string is sent unchanged: `2026-10-01`, or `2026-10-01T09:30:00Z`. A [`SystemTime`] is written as ISO 8601
/// in UTC with milliseconds.
///
/// ```
/// use std::time::SystemTime;
/// use prawnwire::Timestamp;
///
/// let day: Timestamp = "2026-10-01".into();
/// let now: Timestamp = SystemTime::now().into();
/// # let _ = (day, now);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timestamp(String);

impl Timestamp {
    /// The text sent to the API.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Timestamp {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl From<String> for Timestamp {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl From<SystemTime> for Timestamp {
    fn from(time: SystemTime) -> Self {
        Self(iso_utc(time))
    }
}

/// One address or a list of them: `"ada@example.com"`, `["ada@example.com", "grace@example.org"]`.
///
/// A name goes with an address in the usual form, `"Ada Example <ada@example.com>"`. A list is sent to the
/// email routes as one comma separated string, which is how they take it; put a display name that contains a
/// comma in quotes: `"\"Doe, Jane\" <jane@example.org>"`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Addresses(Vec<String>);

impl Addresses {
    /// The addresses, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// The addresses as one string, separated by `", "`.
    pub(crate) fn joined(&self) -> String {
        self.0.join(", ")
    }
}

impl From<&str> for Addresses {
    fn from(address: &str) -> Self {
        Self(vec![address.to_owned()])
    }
}

impl From<String> for Addresses {
    fn from(address: String) -> Self {
        Self(vec![address])
    }
}

impl<S: Into<String>> From<Vec<S>> for Addresses {
    fn from(addresses: Vec<S>) -> Self {
        Self(addresses.into_iter().map(Into::into).collect())
    }
}

impl<S: Into<String>, const N: usize> From<[S; N]> for Addresses {
    fn from(addresses: [S; N]) -> Self {
        Self(addresses.into_iter().map(Into::into).collect())
    }
}

impl<S: Clone + Into<String>> From<&[S]> for Addresses {
    fn from(addresses: &[S]) -> Self {
        Self(addresses.iter().cloned().map(Into::into).collect())
    }
}

/// An address list serializes as the comma separated string the email routes take.
impl Serialize for Addresses {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.joined())
    }
}

/// Deserializes a field that can be absent, `null` or a value into `Option<Option<T>>`: `None` for absent,
/// `Some(None)` for `null`, `Some(Some(value))` for a value. Use with `#[serde(default)]`.
pub(crate) fn absent_null_value<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
