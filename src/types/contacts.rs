//! Newsletter contacts, lists, fields, tags and hooks.

use std::collections::BTreeMap;
use std::fmt;

use serde::ser::Error as _;
use serde::{Deserialize, Serialize, Serializer};

use super::enums::{ConsentSource, ContactEvent, ContactStatus, FieldType, HookEvent};

/// The value of a contact field in [`ContactUpsert`].
///
/// `Null` clears the field. That is different from leaving the field out, which keeps it as it is.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    /// Text of up to 500 characters.
    Text(String),
    /// A whole number, sent as its text by the API.
    Integer(i64),
    /// A finite number. Sending `NaN` or an infinity fails before any request is made.
    Float(f64),
    /// Clears the field.
    Null,
}

impl Serialize for FieldValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text(text) => serializer.serialize_str(text),
            Self::Integer(number) => serializer.serialize_i64(*number),
            Self::Float(number) if number.is_finite() => serializer.serialize_f64(*number),
            Self::Float(_) => Err(S::Error::custom("a contact field number must be finite")),
            Self::Null => serializer.serialize_none(),
        }
    }
}

impl From<&str> for FieldValue {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for FieldValue {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<i64> for FieldValue {
    fn from(number: i64) -> Self {
        Self::Integer(number)
    }
}

impl From<i32> for FieldValue {
    fn from(number: i32) -> Self {
        Self::Integer(i64::from(number))
    }
}

impl From<f64> for FieldValue {
    fn from(number: f64) -> Self {
        Self::Float(number)
    }
}

/// A request to create or update a newsletter contact with [`Contacts::upsert`](crate::Contacts::upsert).
///
/// The contact is found by email. A new contact needs a consent statement. A property you do not set is left
/// out of the request and the contact keeps it; a property you clear is sent as `null`.
///
/// ```
/// use prawnwire::{ContactUpsert, FieldValue};
///
/// let request = ContactUpsert::new("grace@example.org")
///     .with_name("Grace Example")
///     .with_tags(["customer"])
///     .with_field("plan", "pro")
///     .with_field("nickname", FieldValue::Null) // clears the field
///     .with_consent_statement("Ticked the newsletter box at checkout");
/// # let _ = request;
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContactUpsert {
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    // `None` leaves the name alone, `Some(None)` clears it.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<Option<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    fields: BTreeMap<String, FieldValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lists: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    consent_statement: Option<String>,
    // `None` leaves the language alone, `Some(None)` clears it.
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subscribed: Option<bool>,
}

impl ContactUpsert {
    /// An upsert for this email address (trimmed and lowercased by the server).
    pub fn new(email: impl Into<String>) -> Self {
        Self {
            email: Some(email.into()),
            user_id: None,
            name: None,
            fields: BTreeMap::new(),
            tags: Vec::new(),
            lists: Vec::new(),
            consent_statement: None,
            language: None,
            subscribed: None,
        }
    }

    /// An upsert for the contact with this user id, your own id for it. Add an email with [`with_email`](Self::with_email) to
    /// create a contact.
    pub fn by_user_id(user_id: impl Into<String>) -> Self {
        let mut upsert = Self::new(String::new());
        upsert.email = None;
        upsert.user_id = Some(user_id.into());
        upsert
    }

    /// Sets the email address, so a contact found by user id can get one, or a new contact has one.
    pub fn with_email(mut self, email: impl Into<String>) -> Self {
        self.email = Some(email.into());
        self
    }

    /// Sets your own id for the contact, unique in the organization.
    pub fn with_user_id(mut self, user_id: impl Into<String>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// Sets the language tag, such as `en` or `pt-BR`.
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(Some(language.into()));
        self
    }

    /// Clears the language: it is sent as `null`.
    pub fn clear_language(mut self) -> Self {
        self.language = Some(None);
        self
    }

    /// `false` keeps a new contact out of the audience, or unsubscribes an existing one.
    pub fn with_subscribed(mut self, subscribed: bool) -> Self {
        self.subscribed = Some(subscribed);
        self
    }

    /// Sets the name, up to 200 characters.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(Some(name.into()));
        self
    }

    /// Clears the name: it is sent as `null`.
    pub fn clear_name(mut self) -> Self {
        self.name = Some(None);
        self
    }

    /// Sets one field by its key. [`FieldValue::Null`] clears it.
    pub fn with_field(mut self, key: impl Into<String>, value: impl Into<FieldValue>) -> Self {
        self.fields.insert(key.into(), value.into());
        self
    }

    /// Adds tags to the contact's tags: up to 20, trimmed and lowercased, 1 to 50 characters each.
    pub fn with_tags<S: Into<String>>(mut self, tags: impl IntoIterator<Item = S>) -> Self {
        self.tags.extend(tags.into_iter().map(Into::into));
        self
    }

    /// Adds the contact to lists, by list id: up to 20.
    pub fn with_lists<S: Into<String>>(mut self, lists: impl IntoIterator<Item = S>) -> Self {
        self.lists.extend(lists.into_iter().map(Into::into));
        self
    }

    /// How the contact agreed to receive mail. The API requires it when the contact is new.
    pub fn with_consent_statement(mut self, consent_statement: impl Into<String>) -> Self {
        self.consent_statement = Some(consent_statement.into());
        self
    }
}

/// Filters for [`Contacts::list`](crate::Contacts::list).
///
/// With an email set the call is an exact lookup that ignores every other filter, answers at most one contact
/// and has no total.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListContacts {
    pub(crate) email: Option<String>,
    pub(crate) user_id: Option<String>,
    pub(crate) limit: Option<u32>,
    pub(crate) offset: Option<u32>,
    pub(crate) status: Option<ContactStatus>,
    pub(crate) tag: Option<String>,
}

impl ListContacts {
    /// No filters: the first 50 contacts, paged by email address.
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks one contact up by its exact email, ignoring case.
    pub fn with_email(mut self, email: impl Into<String>) -> Self {
        self.email = Some(email.into());
        self
    }

    /// Looks one contact up by your own user id, like [`with_email`](Self::with_email).
    pub fn with_user_id(mut self, user_id: impl Into<String>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// The page size, 1 to 200.
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// How many contacts to skip, 0 to 10,000.
    pub fn with_offset(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Only contacts in this state.
    pub fn with_status(mut self, status: impl Into<ContactStatus>) -> Self {
        self.status = Some(status.into());
        self
    }

    /// Only contacts with this tag.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }
}

/// The newest subscribers or the most recent leavers, for [`Contacts::recent`](crate::Contacts::recent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentContacts {
    pub(crate) event: ContactEvent,
    pub(crate) limit: Option<u32>,
}

impl RecentContacts {
    /// Which contacts to list.
    pub fn new(event: impl Into<ContactEvent>) -> Self {
        Self {
            event: event.into(),
            limit: None,
        }
    }

    /// How many to list, 1 to 100. The API's default is 25.
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

/// How and when a contact agreed to receive mail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consent {
    /// How it was recorded.
    pub source: ConsentSource,
    /// When.
    pub at: String,
}

/// A newsletter contact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Contact {
    /// The contact's id.
    pub id: String,
    /// Their email address.
    pub email: String,
    /// Your own id for them.
    pub user_id: Option<String>,
    /// Their language tag, such as `en` or `pt-BR`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Their name.
    pub name: Option<String>,
    /// Where they stand. A contact that unsubscribed, bounced or complained is never resubscribed.
    pub status: ContactStatus,
    /// Their tags.
    pub tags: Vec<String>,
    /// Their field values by field key. The keys are your own data and are never renamed.
    pub fields: BTreeMap<String, String>,
    /// The ids of their lists. `None` where the API leaves them out: in a paged listing and in
    /// [`Contacts::recent`](crate::Contacts::recent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lists: Option<Vec<String>>,
    /// How and when they agreed to receive mail.
    pub consent: Consent,
    /// When they were added.
    pub created_at: String,
    /// When their status last changed.
    pub status_changed_at: String,
}

/// The answer to [`Contacts::upsert`](crate::Contacts::upsert).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpsertResult {
    /// `true` when the contact was created, `false` when it existed and was updated.
    pub created: bool,
    /// The contact, with its lists.
    #[serde(alias = "data")]
    pub contact: Contact,
}

/// A page of contacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactPage {
    /// The contacts.
    #[serde(alias = "data")]
    pub contacts: Vec<Contact>,
    /// How many contacts match, not only this page. `None` for a lookup by email.
    #[serde(default)]
    pub total: Option<u64>,
}

/// A list of contacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ContactList {
    /// The list's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Whether new members confirm by email first.
    pub double_opt_in: bool,
    /// How many subscribed members it has.
    pub member_count: u64,
    /// When it was created.
    pub created_at: String,
}

/// A field a contact can hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactField {
    /// The key to use in [`ContactUpsert::with_field`].
    pub key: String,
    /// The label shown to people.
    pub label: String,
    /// The type of the field.
    #[serde(rename = "type")]
    pub kind: FieldType,
}

/// A tag in use and how many contacts carry it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagCount {
    /// The tag.
    pub tag: String,
    /// How many contacts carry it.
    pub count: u64,
}

/// A newsletter hook, as created. The secret is in this answer only.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Hook {
    /// The hook's id.
    pub id: String,
    /// The event it listens to.
    pub event: HookEvent,
    /// The address it posts to.
    pub target_url: String,
    /// When it was created.
    pub created_at: String,
    /// The secret that signs every delivery, starting with `whsec_`. Keep it: it is never shown again. Use
    /// [`webhooks::verify_signature`](crate::webhooks::verify_signature) with it.
    pub secret: String,
}

impl fmt::Debug for Hook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hook")
            .field("id", &self.id)
            .field("event", &self.event)
            .field("target_url", &self.target_url)
            .field("created_at", &self.created_at)
            .field("secret", &"<redacted>")
            .finish()
    }
}
