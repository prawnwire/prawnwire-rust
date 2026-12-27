//! Sending email, and reading what was sent.

use std::collections::BTreeMap;
use std::ops::Deref;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::common::{Addresses, Timestamp};
use super::enums::{EmailEventType, EmailStatus, MessageStream};

/// A file attached to a message, or an image shown inline in its HTML.
///
/// ```
/// use prawnwire::Attachment;
///
/// let file = Attachment::from_bytes("hello.txt", b"Hello, Ada.").with_content_type("text/plain");
/// let logo = Attachment::from_base64("logo.png", "iVBORw0KGgo=")
///     .with_content_type("image/png")
///     .with_content_id("logo"); // reference it in the HTML as <img src="cid:logo">
/// # let _ = (file, logo);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Attachment {
    name: String,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_type: Option<String>,
    #[serde(rename = "ContentID", skip_serializing_if = "Option::is_none")]
    content_id: Option<String>,
}

impl Attachment {
    /// An attachment whose content is base64 text, sent unchanged.
    pub fn from_base64(name: impl Into<String>, base64: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            content: base64.into(),
            content_type: None,
            content_id: None,
        }
    }

    /// An attachment whose content is raw bytes; they are base64 encoded for you.
    pub fn from_bytes(name: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        Self::from_base64(name, STANDARD.encode(bytes))
    }

    /// The media type, for example `application/pdf`. The API assumes `application/octet-stream` without one.
    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    /// Makes the attachment inline: the HTML refers to it as `cid:<content_id>`.
    pub fn with_content_id(mut self, content_id: impl Into<String>) -> Self {
        self.content_id = Some(content_id.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
struct Header {
    name: String,
    value: String,
}

/// One message to send with [`Emails::send`](crate::Emails::send) or
/// [`Emails::send_batch`](crate::Emails::send_batch).
///
/// A message needs a sender on one of your verified domains, at least one recipient, and a `text` body, an
/// `html` body or both. At most 50 recipients across `to`, `cc` and `bcc`, and 10 MiB for the bodies and
/// attachments together.
///
/// ```
/// use prawnwire::SendEmail;
///
/// let message = SendEmail::new("Ada <ada@example.com>", ["grace@example.org", "alan@example.net"], "Welcome")
///     .with_text("Hi, welcome aboard.")
///     .with_html("<p>Hi, welcome aboard.</p>")
///     .with_tag("welcome")
///     .with_header("X-Campaign", "onboarding");
/// # let _ = message;
/// ```
///
/// Serializing a message writes the JSON body the API takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SendEmail {
    from: String,
    to: Addresses,
    #[serde(skip_serializing_if = "Option::is_none")]
    cc: Option<Addresses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bcc: Option<Addresses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<Addresses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(rename = "HtmlBody", skip_serializing_if = "Option::is_none")]
    html: Option<String>,
    #[serde(rename = "TextBody", skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    headers: Vec<Header>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    metadata: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    attachments: Vec<Attachment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    track_opens: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message_stream: Option<MessageStream>,
}

impl SendEmail {
    /// A message from `from` to `to`, with a subject. `from` is one address, optionally with a display name;
    /// `to` is one address or a list.
    pub fn new(
        from: impl Into<String>,
        to: impl Into<Addresses>,
        subject: impl Into<String>,
    ) -> Self {
        let mut message = Self::without_subject(from, to);
        message.subject = Some(subject.into());
        message
    }

    /// A message with no subject, which the API accepts.
    pub fn without_subject(from: impl Into<String>, to: impl Into<Addresses>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            cc: None,
            bcc: None,
            reply_to: None,
            subject: None,
            html: None,
            text: None,
            tag: None,
            headers: Vec::new(),
            metadata: BTreeMap::new(),
            attachments: Vec::new(),
            track_opens: None,
            message_stream: None,
        }
    }

    /// Copies.
    pub fn with_cc(mut self, cc: impl Into<Addresses>) -> Self {
        self.cc = Some(cc.into());
        self
    }

    /// Blind copies.
    pub fn with_bcc(mut self, bcc: impl Into<Addresses>) -> Self {
        self.bcc = Some(bcc.into());
        self
    }

    /// Where replies go.
    pub fn with_reply_to(mut self, reply_to: impl Into<Addresses>) -> Self {
        self.reply_to = Some(reply_to.into());
        self
    }

    /// The HTML body.
    pub fn with_html(mut self, html: impl Into<String>) -> Self {
        self.html = Some(html.into());
        self
    }

    /// The plain text body.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// A tag to group messages by, up to 1000 characters.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Adds a custom header. Headers keep the order they are added in.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(Header {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    /// Adds several custom headers, in order.
    pub fn with_headers<N, V>(mut self, headers: impl IntoIterator<Item = (N, V)>) -> Self
    where
        N: Into<String>,
        V: Into<String>,
    {
        for (name, value) in headers {
            self = self.with_header(name, value);
        }
        self
    }

    /// Adds metadata: up to 10 entries with keys of 1 to 20 characters and values of up to 80 characters.
    pub fn with_metadata<K, V>(mut self, metadata: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        self.metadata.extend(
            metadata
                .into_iter()
                .map(|(key, value)| (key.into(), value.into())),
        );
        self
    }

    /// Adds an attachment.
    pub fn with_attachment(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Asks for open tracking. The API accepts the flag and ignores it for now.
    pub fn with_track_opens(mut self, track_opens: bool) -> Self {
        self.track_opens = Some(track_opens);
        self
    }

    /// Sends through another stream. [`MessageStream::Broadcast`] sends newsletter mail.
    pub fn with_message_stream(mut self, stream: MessageStream) -> Self {
        self.message_stream = Some(stream);
        self
    }
}

/// A message sent with a template: the fields of [`SendEmail`] without a subject or a body, plus the template and the
/// values it writes.
///
/// ```
/// use serde_json::json;
/// use prawnwire::SendTemplate;
///
/// let message = SendTemplate::with_alias(
///     "Northwind <billing@example.com>",
///     "ada@example.com",
///     "receipt",
///     json!({ "name": "Ada", "receipt_id": "R-7" }),
/// )
/// .with_tag("receipts");
/// # let _ = message;
/// ```
///
/// A value the template writes outside any section is required: a model without it is refused with code `1120`.
/// Serializing a message writes the JSON body the API takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SendTemplate {
    from: String,
    to: Addresses,
    #[serde(skip_serializing_if = "Option::is_none")]
    cc: Option<Addresses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bcc: Option<Addresses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<Addresses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    template_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    template_alias: Option<String>,
    template_model: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    headers: Vec<Header>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    metadata: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    attachments: Vec<Attachment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message_stream: Option<MessageStream>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inline_css: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    add_to_contacts: Option<bool>,
}

impl SendTemplate {
    fn new(from: String, to: Addresses, template_model: serde_json::Value) -> Self {
        Self {
            from,
            to,
            cc: None,
            bcc: None,
            reply_to: None,
            template_id: None,
            template_alias: None,
            template_model,
            tag: None,
            headers: Vec::new(),
            metadata: BTreeMap::new(),
            attachments: Vec::new(),
            message_stream: None,
            inline_css: None,
            add_to_contacts: None,
        }
    }

    /// A message from `from` to `to` with the template of this alias. The keys of `model` are yours and are never renamed.
    pub fn with_alias(
        from: impl Into<String>,
        to: impl Into<Addresses>,
        alias: impl Into<String>,
        model: serde_json::Value,
    ) -> Self {
        let mut message = Self::new(from.into(), to.into(), model);
        message.template_alias = Some(alias.into());
        message
    }

    /// A message from `from` to `to` with the template of this number.
    pub fn with_id(
        from: impl Into<String>,
        to: impl Into<Addresses>,
        template_id: u64,
        model: serde_json::Value,
    ) -> Self {
        let mut message = Self::new(from.into(), to.into(), model);
        message.template_id = Some(template_id);
        message
    }

    /// Copies.
    pub fn with_cc(mut self, cc: impl Into<Addresses>) -> Self {
        self.cc = Some(cc.into());
        self
    }

    /// Blind copies.
    pub fn with_bcc(mut self, bcc: impl Into<Addresses>) -> Self {
        self.bcc = Some(bcc.into());
        self
    }

    /// Where replies go.
    pub fn with_reply_to(mut self, reply_to: impl Into<Addresses>) -> Self {
        self.reply_to = Some(reply_to.into());
        self
    }

    /// A tag to group messages by, up to 1000 characters.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Adds a custom header. Headers keep the order they are added in.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(Header {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    /// Adds metadata: up to 10 entries with keys of 1 to 20 characters and values of up to 80 characters.
    pub fn with_metadata<K, V>(mut self, metadata: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        self.metadata.extend(
            metadata
                .into_iter()
                .map(|(key, value)| (key.into(), value.into())),
        );
        self
    }

    /// Adds an attachment.
    pub fn with_attachment(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Sends through another stream.
    pub fn with_message_stream(mut self, stream: MessageStream) -> Self {
        self.message_stream = Some(stream);
        self
    }

    /// Accepted and ignored by the API.
    pub fn with_inline_css(mut self, inline_css: bool) -> Self {
        self.inline_css = Some(inline_css);
        self
    }

    /// Adds the recipient to your contacts.
    pub fn with_add_to_contacts(mut self, add_to_contacts: bool) -> Self {
        self.add_to_contacts = Some(add_to_contacts);
        self
    }
}

/// The result of a send that the API accepted.
///
/// A live key answers `message == "OK"`; a test key answers `"Test job accepted"` and queues nothing.
/// For a broadcast, `message_stream` and `recipient_results` are set too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct SendResult {
    /// The `To` string as submitted.
    pub to: String,
    /// When the message was submitted.
    pub submitted_at: String,
    /// The message's id, for [`Emails::get`](crate::Emails::get).
    #[serde(rename(deserialize = "MessageID"))]
    pub message_id: String,
    /// Always `0` for an accepted message.
    pub error_code: i64,
    /// `"OK"`, `"Test job accepted"`, or a note about recipients that were suppressed.
    pub message: String,
    /// `Some` for a broadcast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_stream: Option<MessageStream>,
    /// The outcome per recipient of a broadcast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient_results: Option<Vec<RecipientResult>>,
}

/// The outcome for one recipient of a broadcast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct RecipientResult {
    /// The recipient address.
    pub to: String,
    /// `0` for accepted; `405` for a spent limit; `406` for a recipient that is inactive after an unsubscribe,
    /// a bounce or a complaint.
    pub error_code: i64,
    /// A message about the outcome.
    pub message: String,
    /// The message's id, when the recipient was accepted.
    #[serde(
        default,
        rename(deserialize = "MessageID"),
        skip_serializing_if = "Option::is_none"
    )]
    pub message_id: Option<String>,
    /// When the message was submitted, when the recipient was accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at: Option<String>,
}

/// A message of a batch the API refused. The messages around it are not affected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct BatchRefusal {
    /// Why: for example `300` for an invalid field, `405` for a spent allowance.
    pub error_code: i64,
    /// A message about the refusal.
    pub message: String,
}

/// The outcome of one message of [`Emails::send_batch`](crate::Emails::send_batch). The API answers HTTP 200 for
/// a batch it could read, so check each element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchResult {
    /// The message was accepted.
    Sent(SendResult),
    /// The message was refused.
    Refused(BatchRefusal),
}

impl BatchResult {
    /// Whether the message was accepted.
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Sent(_))
    }

    /// The API's code: `0` for an accepted message.
    pub fn error_code(&self) -> i64 {
        match self {
            Self::Sent(sent) => sent.error_code,
            Self::Refused(refusal) => refusal.error_code,
        }
    }
}

/// Serializes the outcome with an `ok` flag in front of its own fields.
impl Serialize for BatchResult {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let fields = match self {
            Self::Sent(sent) => serde_json::to_value(sent),
            Self::Refused(refusal) => serde_json::to_value(refusal),
        }
        .map_err(serde::ser::Error::custom)?;
        let serde_json::Value::Object(fields) = fields else {
            return Err(serde::ser::Error::custom("a batch outcome is an object"));
        };
        let mut map = serializer.serialize_map(Some(fields.len() + 1))?;
        map.serialize_entry("ok", &self.is_ok())?;
        for (name, value) in &fields {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for BatchResult {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let accepted = value.get("ErrorCode").and_then(serde_json::Value::as_i64) == Some(0);
        if accepted {
            serde_json::from_value(value)
                .map(Self::Sent)
                .map_err(D::Error::custom)
        } else {
            serde_json::from_value(value)
                .map(Self::Refused)
                .map_err(D::Error::custom)
        }
    }
}

/// Filters for [`Emails::list`](crate::Emails::list). Filters combine with AND; an empty string is ignored.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListEmails {
    pub(crate) count: Option<u32>,
    pub(crate) offset: Option<u32>,
    pub(crate) status: Option<EmailStatus>,
    pub(crate) recipient: Option<String>,
    pub(crate) from_email: Option<String>,
    pub(crate) tag: Option<String>,
    pub(crate) subject: Option<String>,
    pub(crate) from_date: Option<Timestamp>,
    pub(crate) to_date: Option<Timestamp>,
    pub(crate) message_stream: Option<MessageStream>,
}

impl ListEmails {
    /// No filters: the 50 newest messages.
    pub fn new() -> Self {
        Self::default()
    }

    /// The page size, 1 to 500. `count + offset` must be at most 10,000.
    pub fn with_count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    /// How many messages to skip.
    pub fn with_offset(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Only messages in this state.
    pub fn with_status(mut self, status: impl Into<EmailStatus>) -> Self {
        self.status = Some(status.into());
        self
    }

    /// Only messages to this exact address, across To, Cc and Bcc.
    pub fn with_recipient(mut self, recipient: impl Into<String>) -> Self {
        self.recipient = Some(recipient.into());
        self
    }

    /// Only messages from this exact address.
    pub fn with_from_email(mut self, from_email: impl Into<String>) -> Self {
        self.from_email = Some(from_email.into());
        self
    }

    /// Only messages with this exact tag.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Only messages whose subject contains this text.
    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// Only messages submitted at or after this time. A bare day (`2026-10-01`) starts at midnight UTC.
    pub fn with_from_date(mut self, from_date: impl Into<Timestamp>) -> Self {
        self.from_date = Some(from_date.into());
        self
    }

    /// Only messages submitted at or before this time. A bare day runs to the end of that UTC day.
    pub fn with_to_date(mut self, to_date: impl Into<Timestamp>) -> Self {
        self.to_date = Some(to_date.into());
        self
    }

    /// Lists transactional mail (the default) or newsletter messages.
    pub fn with_message_stream(mut self, stream: MessageStream) -> Self {
        self.message_stream = Some(stream);
        self
    }
}

/// A recipient of a stored message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct EmailRecipient {
    /// The address.
    pub email: String,
    /// The display name, if there is one.
    pub name: Option<String>,
}

/// A stored outbound message, as listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct EmailSummary {
    /// The tag, or an empty string.
    pub tag: String,
    /// The message's id.
    #[serde(rename(deserialize = "MessageID"))]
    pub message_id: String,
    /// The stream it went through.
    pub message_stream: MessageStream,
    /// The To recipients.
    pub to: Vec<EmailRecipient>,
    /// The Cc recipients.
    pub cc: Vec<EmailRecipient>,
    /// The Bcc recipients.
    pub bcc: Vec<EmailRecipient>,
    /// Every recipient address, including suppressed ones.
    pub recipients: Vec<String>,
    /// When it was submitted.
    pub received_at: String,
    /// The sender, as `"Name" <address>` or a bare address.
    pub from: String,
    /// The subject.
    pub subject: String,
    /// Where it stands.
    pub status: EmailStatus,
    /// The file names of its attachments.
    pub attachments: Vec<String>,
    /// Always `false` for now.
    pub track_opens: bool,
    /// Always `"None"` for now.
    pub track_links: String,
    /// The metadata it was sent with.
    pub metadata: BTreeMap<String, String>,
    /// Always `false`.
    pub sandboxed: bool,
}

/// A page of [`EmailSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct EmailPage {
    /// How many messages match, not only this page.
    pub total_count: u64,
    /// This page, newest first.
    pub messages: Vec<EmailSummary>,
}

/// Something that happened to a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct EmailEvent {
    /// The recipient it concerns, or an empty string for an event about the whole message.
    pub recipient: String,
    /// What happened.
    #[serde(rename(serialize = "type", deserialize = "Type"))]
    pub kind: EmailEventType,
    /// When.
    pub received_at: String,
    /// A note, such as the receiving server's answer.
    #[serde(deserialize_with = "summary_of_details")]
    pub details: Option<String>,
}

/// The API writes an event's detail as `{"Summary": "..."}`, or `{}` when there is none.
fn summary_of_details<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Details {
        #[serde(default)]
        summary: Option<String>,
    }
    Ok(Option::<Details>::deserialize(deserializer)?.and_then(|details| details.summary))
}

/// One stored message with its bodies and delivery events. It dereferences to its [`EmailSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "PascalCase"))]
pub struct EmailDetails {
    /// The fields a listing shows.
    #[serde(flatten)]
    pub summary: EmailSummary,
    /// The plain text body, or an empty string.
    pub text_body: String,
    /// The HTML body, or an empty string.
    pub html_body: String,
    /// What happened to the message, oldest first.
    #[serde(rename(serialize = "events", deserialize = "MessageEvents"))]
    pub events: Vec<EmailEvent>,
}

impl Deref for EmailDetails {
    type Target = EmailSummary;

    fn deref(&self) -> &EmailSummary {
        &self.summary
    }
}
