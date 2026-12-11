//! Addresses the organization will not send to.

use serde::{Deserialize, Serialize};

use super::common::Timestamp;
use super::enums::{SuppressionOrigin, SuppressionReason, SuppressionStatus};

/// Filters for [`Suppressions::list`](crate::Suppressions::list). An entry must match every filter given.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListSuppressions {
    pub(crate) reason: Option<SuppressionReason>,
    pub(crate) origin: Option<SuppressionOrigin>,
    pub(crate) from_date: Option<Timestamp>,
    pub(crate) to_date: Option<Timestamp>,
    pub(crate) email_address: Option<String>,
}

impl ListSuppressions {
    /// No filters: every suppression.
    pub fn new() -> Self {
        Self::default()
    }

    /// Only suppressions with this reason.
    pub fn with_reason(mut self, reason: impl Into<SuppressionReason>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Only suppressions with this origin.
    pub fn with_origin(mut self, origin: impl Into<SuppressionOrigin>) -> Self {
        self.origin = Some(origin.into());
        self
    }

    /// Only suppressions created at or after this day or time.
    pub fn with_from_date(mut self, from_date: impl Into<Timestamp>) -> Self {
        self.from_date = Some(from_date.into());
        self
    }

    /// Only suppressions created at or before this day or time. A bare day runs to the end of that UTC day.
    pub fn with_to_date(mut self, to_date: impl Into<Timestamp>) -> Self {
        self.to_date = Some(to_date.into());
        self
    }

    /// Only this address, compared without regard to case.
    pub fn with_email_address(mut self, email_address: impl Into<String>) -> Self {
        self.email_address = Some(email_address.into());
        self
    }
}

/// A suppressed address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct Suppression {
    /// The address.
    pub email_address: String,
    /// Why it is suppressed.
    pub suppression_reason: SuppressionReason,
    /// Who suppressed it.
    pub origin: SuppressionOrigin,
    /// When.
    pub created_at: String,
}

/// What happened to one address of a request to add or remove suppressions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct SuppressionResult {
    /// The address in lowercase, or the trimmed text of an entry that was not an address.
    pub email_address: String,
    /// The outcome. An invalid entry is `Failed` and the rest are still processed.
    pub status: SuppressionStatus,
    /// Why an entry failed.
    pub message: Option<String>,
}
