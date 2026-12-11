//! Webhook endpoints for agent mailbox events.

use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};

use super::enums::{DeliveryStatus, WebhookEvent, WebhookScope};

/// A request to add a webhook endpoint with
/// [`AgentWebhooks::create`](crate::AgentWebhooks::create).
///
/// ```
/// use prawnwire::{CreateWebhook, WebhookEvent};
///
/// let request = CreateWebhook::new(
///     "https://example.com/webhooks/prawnwire",
///     [WebhookEvent::MessageReceived, WebhookEvent::MessageBounced],
/// )
/// .with_description("Support agent");
/// # let _ = request;
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreateWebhook {
    url: String,
    events: Vec<WebhookEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
}

impl CreateWebhook {
    /// An endpoint at a public https address, for one to four events.
    pub fn new(url: impl Into<String>, events: impl IntoIterator<Item = WebhookEvent>) -> Self {
        Self {
            url: url.into(),
            events: events.into_iter().collect(),
            description: None,
        }
    }

    /// A description, up to 200 characters.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// An agent webhook endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Webhook {
    /// The endpoint's id.
    pub id: String,
    /// The address it posts to.
    pub url: String,
    /// Its description.
    pub description: Option<String>,
    /// The events it listens to.
    pub events: Vec<WebhookEvent>,
    /// Whether it hears about the mailboxes the creating key made, or all of them.
    pub mailboxes: WebhookScope,
    /// Whether it is on. Prawnwire turns an endpoint off after three days of failures.
    pub enabled: bool,
    /// Why it is off.
    pub disabled_reason: Option<String>,
    /// The last four characters of its secret.
    pub secret_hint: String,
    /// When it was created.
    pub created_at: String,
}

/// An endpoint as created, with its secret. It dereferences to its [`Webhook`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedWebhook {
    /// The endpoint.
    #[serde(flatten)]
    pub webhook: Webhook,
    /// The secret that signs every delivery, starting with `whsec_`. Keep it: it is never shown again. Use
    /// [`webhooks::verify_signature`](crate::webhooks::verify_signature) with it.
    pub secret: String,
}

impl Deref for CreatedWebhook {
    type Target = Webhook;

    fn deref(&self) -> &Webhook {
        &self.webhook
    }
}

impl fmt::Debug for CreatedWebhook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreatedWebhook")
            .field("webhook", &self.webhook)
            .field("secret", &"<redacted>")
            .finish()
    }
}

/// Paging for [`AgentWebhooks::deliveries`](crate::AgentWebhooks::deliveries).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListDeliveries {
    pub(crate) limit: Option<u32>,
    pub(crate) offset: Option<u32>,
}

impl ListDeliveries {
    /// The first page, with the API's default size.
    pub fn new() -> Self {
        Self::default()
    }

    /// The page size, 1 to 100. The API's default is 25.
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// How many deliveries to skip, 0 to 10,000.
    pub fn with_offset(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }
}

/// One delivery of an event to an endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Delivery {
    /// The delivery's id.
    pub id: String,
    /// The event: an agent event name, or `webhook.test`.
    pub event: String,
    /// Where it stands.
    pub status: DeliveryStatus,
    /// How many times delivery was tried.
    pub attempts: u64,
    /// The HTTP status the endpoint last answered with.
    pub last_status: Option<u16>,
    /// What went wrong the last time, for example `timeout`.
    pub last_error: Option<String>,
    /// When delivery was last tried.
    pub last_attempt_at: Option<String>,
    /// When it will be tried next.
    pub next_attempt_at: Option<String>,
    /// When it was delivered.
    pub delivered_at: Option<String>,
    /// When it was queued.
    pub created_at: String,
}

/// A page of deliveries, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryPage {
    /// The deliveries.
    #[serde(alias = "data")]
    pub deliveries: Vec<Delivery>,
    /// How many deliveries the endpoint has, not only this page.
    pub total: u64,
}
