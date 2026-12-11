//! The organization, its domains and members, and the public plans.

use serde::{Deserialize, Serialize};

use super::enums::{DomainStatus, MemberRole};

/// The organization and the key a request is authenticated as. See [`Prawnwire::me`](crate::Prawnwire::me).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    /// The organization.
    pub org: Org,
    /// The API key in use.
    pub key: KeyInfo,
}

/// An organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Org {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its slug.
    pub slug: String,
}

/// What the API knows about the key in use. The key itself is never returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct KeyInfo {
    /// The key's id.
    pub id: String,
    /// The name it was given in the console.
    pub name: String,
    /// The first characters of the key, such as `pw_live_abcd`.
    pub prefix: String,
    /// The scopes it carries, such as `email:send`.
    pub scopes: Vec<String>,
    /// Whether it is a test key (`pw_test_`), which validates sends but queues nothing.
    pub test: bool,
    /// The addresses and ranges the key may be used from. Empty means any.
    pub allowed_ips: Vec<String>,
    /// The domains the key may send from. Empty means any verified domain.
    pub allowed_domains: Vec<String>,
}

/// A domain of the organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Domain {
    /// The domain name.
    pub domain: String,
    /// Whether it is verified.
    pub status: DomainStatus,
    /// When it was verified, if it was.
    pub verified_at: Option<String>,
    /// When it was added.
    pub created_at: String,
}

/// A member of the organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Member {
    /// Their email address.
    pub email: String,
    /// Their name.
    pub name: String,
    /// Their role.
    pub role: MemberRole,
    /// When they joined.
    pub joined_at: String,
}

/// A price. The amount is text with two decimal places, and the same amount in minor units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Money {
    /// The amount as decimal text, for example `"49.00"`.
    pub amount: String,
    /// The amount in minor units, for example `4900`.
    pub amount_minor: i64,
    /// The currency code, for example `USD`.
    pub currency: String,
}

/// The monthly and yearly price of a plan or tier. `None` when there is no list price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prices {
    /// The price per month.
    pub month: Option<Money>,
    /// The price per year.
    pub year: Option<Money>,
}

/// What a plan includes. A limit is `None` where the plan has no fixed figure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct PlanLimits {
    /// Mailboxes.
    pub mailboxes: Option<u64>,
    /// Throwaway agent mailboxes.
    pub throwaway_mailboxes: Option<u64>,
    /// Domains.
    pub domains: Option<u64>,
    /// Storage in megabytes.
    pub storage_mb: Option<u64>,
    /// Aliases.
    pub aliases: Option<u64>,
    /// API emails per month.
    pub api_emails_per_month: Option<u64>,
    /// Newsletter contacts.
    pub newsletter_contacts: Option<u64>,
    /// Newsletter sends per month.
    pub newsletter_sends_per_month: Option<u64>,
}

/// A plan a customer can choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Plan {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// A short description.
    pub description: Option<String>,
    /// Whether it is the plan a new organization starts on.
    pub is_default: bool,
    /// Whether it has no list price and needs a conversation with sales.
    pub contact_sales: bool,
    /// What it costs.
    pub prices: Prices,
    /// How many months a year of it saves when paid yearly.
    pub annual_months_free: Option<u64>,
    /// What it includes.
    pub limits: PlanLimits,
}

/// A paid tier of the Newsletters product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct NewsletterTier {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The contacts it covers.
    pub contacts: u64,
    /// The sends per month it covers.
    pub sends_per_month: u64,
    /// What it costs.
    pub prices: Prices,
    /// How many months a year of it saves when paid yearly.
    pub annual_months_free: Option<u64>,
}

/// What larger Newsletters volumes cost: a conversation with sales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct LargerVolumes {
    /// Always `true`: above the tiers there is no list price.
    pub contact_sales: bool,
    /// The contact count above which the tiers stop.
    pub above_contacts: u64,
}

/// The public plans and Newsletters tiers. See [`Plans::list`](crate::Plans::list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct PlanList {
    /// The plans a customer can choose.
    #[serde(alias = "data")]
    pub plans: Vec<Plan>,
    /// The paid Newsletters tiers.
    pub newsletter_tiers: Vec<NewsletterTier>,
    /// What lies above the largest tier.
    pub newsletter_larger_volumes: LargerVolumes,
}
