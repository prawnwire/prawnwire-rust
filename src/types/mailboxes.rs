//! Agent mailboxes: mailboxes, mail, threads, keys and policy.

use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};

use super::common::{absent_null_value, Timestamp};
use super::enums::{Folder, MailboxAccess, MailboxKind, MailboxStatus};

/// A request to create an agent mailbox with
/// [`AgentMailboxes::create`](crate::AgentMailboxes::create).
///
/// ```
/// use prawnwire::{CreateMailbox, KeyOptions, MailboxAccess, MailboxKind};
///
/// // A throwaway mailbox for a sign-up test: it only receives, and deletes itself after an hour.
/// let request = CreateMailbox::new("walk-3", "example.com", "Sign-up walk 3", MailboxKind::Throwaway)
///     .with_expires_in(3600)
///     .with_mailbox_key(KeyOptions::new().with_access(MailboxAccess::Read).with_days(1));
/// # let _ = request;
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreateMailbox {
    local_part: String,
    domain: String,
    name: String,
    kind: MailboxKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_in: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mailbox_key: Option<KeyOptions>,
}

impl CreateMailbox {
    /// A mailbox `local_part@domain`. The domain must be verified and hosted for the organization; the name is
    /// 1 to 60 characters.
    pub fn new(
        local_part: impl Into<String>,
        domain: impl Into<String>,
        name: impl Into<String>,
        kind: impl Into<MailboxKind>,
    ) -> Self {
        Self {
            local_part: local_part.into(),
            domain: domain.into(),
            name: name.into(),
            kind: kind.into(),
            expires_in: None,
            mailbox_key: None,
        }
    }

    /// Seconds until a throwaway mailbox deletes itself, 600 to 604800. The API's default is one day. A kept
    /// mailbox refuses it.
    pub fn with_expires_in(mut self, seconds: u32) -> Self {
        self.expires_in = Some(seconds);
        self
    }

    /// Also makes a mailbox key, answered in [`CreatedMailbox::mailbox_key`].
    pub fn with_mailbox_key(mut self, options: KeyOptions) -> Self {
        self.mailbox_key = Some(options);
        self
    }
}

/// What a mailbox key may do, and for how long. Whatever you leave out takes the API's default: read access for
/// 7 days, named after the API key with ` (API)` added.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct KeyOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    access: Option<MailboxAccess>,
    #[serde(skip_serializing_if = "Option::is_none")]
    days: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

impl KeyOptions {
    /// All defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// What the key may do.
    pub fn with_access(mut self, access: impl Into<MailboxAccess>) -> Self {
        self.access = Some(access.into());
        self
    }

    /// How many days the key lasts, 1 to 365.
    pub fn with_days(mut self, days: u32) -> Self {
        self.days = Some(days);
        self
    }

    /// A name for the key, up to 60 characters.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Changes to a mailbox for [`AgentMailboxes::update`](crate::AgentMailboxes::update). An empty change is valid
/// and changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct MailboxChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_in: Option<u32>,
}

impl MailboxChanges {
    /// No changes yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Renames the mailbox.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Moves a throwaway mailbox's expiry to this many seconds from now, 600 to 604800.
    pub fn with_expires_in(mut self, seconds: u32) -> Self {
        self.expires_in = Some(seconds);
        self
    }
}

/// An agent mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Mailbox {
    /// Its address.
    pub address: String,
    /// Its name.
    pub name: String,
    /// Whether it is kept or throwaway.
    pub kind: MailboxKind,
    /// Where it is in its life. A mailbox that is `Creating` cannot be read yet.
    pub status: MailboxStatus,
    /// Whether sending is switched off.
    pub paused: bool,
    /// When a throwaway mailbox deletes itself. `None` for a kept mailbox.
    pub expires_at: Option<String>,
    /// When it was created.
    pub created_at: String,
}

/// A key that opens one mailbox. The key itself is shown once.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct MailboxKey {
    /// The key's id.
    pub id: String,
    /// The key, starting with `pwmk_`. Keep it: it is never shown again.
    pub key: String,
    /// What it may do.
    pub access: MailboxAccess,
    /// When it stops working.
    pub expires_at: String,
}

impl fmt::Debug for MailboxKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailboxKey")
            .field("id", &self.id)
            .field("key", &"<redacted>")
            .field("access", &self.access)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// A mailbox as created. It dereferences to its [`Mailbox`].
///
/// The API answers HTTP 201 for a mailbox that is ready and 202 for one that is still being created; both are
/// success, and [`Mailbox::status`] tells which. Poll [`AgentMailboxes::get`](crate::AgentMailboxes::get) until
/// it is `Ready`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct CreatedMailbox {
    /// The mailbox.
    #[serde(flatten)]
    pub mailbox: Mailbox,
    /// The mailbox key, if one was asked for. Three states: `None` when none was asked for, `Some(None)` when
    /// one was asked for and could not be made, `Some(Some(key))` otherwise.
    #[serde(
        default,
        deserialize_with = "absent_null_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub mailbox_key: Option<Option<MailboxKey>>,
}

impl Deref for CreatedMailbox {
    type Target = Mailbox;

    fn deref(&self) -> &Mailbox {
        &self.mailbox
    }
}

/// Paging for [`AgentMailboxes::list`](crate::AgentMailboxes::list) and the thread listing: a page size and
/// the cursor of the previous page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    pub(crate) limit: Option<u32>,
    pub(crate) cursor: Option<String>,
}

impl Page {
    /// The first page, with the API's default size.
    pub fn new() -> Self {
        Self::default()
    }

    /// The page size, 1 to 100.
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// The `next_cursor` of the previous page, unchanged. Cursors are opaque.
    pub fn with_cursor(mut self, cursor: impl Into<String>) -> Self {
        self.cursor = Some(cursor.into());
        self
    }
}

/// A page of mailboxes, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct MailboxPage {
    /// The mailboxes.
    #[serde(alias = "data")]
    pub mailboxes: Vec<Mailbox>,
    /// Pass it as the cursor of the next call. `None` on the last page.
    pub next_cursor: Option<String>,
}

/// Filters for [`MailboxMessages::list`](crate::MailboxMessages::list). `to`, `from` and `subject` are
/// substring filters; blank values are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListMessages {
    pub(crate) since: Option<Timestamp>,
    pub(crate) to: Option<String>,
    pub(crate) from: Option<String>,
    pub(crate) subject: Option<String>,
    pub(crate) page: Page,
}

impl ListMessages {
    /// No filters: the newest messages.
    pub fn new() -> Self {
        Self::default()
    }

    /// Only mail that arrived at or after this time.
    pub fn with_since(mut self, since: impl Into<Timestamp>) -> Self {
        self.since = Some(since.into());
        self
    }

    /// Only mail whose recipients contain this text.
    pub fn with_to(mut self, to: impl Into<String>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// Only mail whose sender contains this text.
    pub fn with_from(mut self, from: impl Into<String>) -> Self {
        self.from = Some(from.into());
        self
    }

    /// Only mail whose subject contains this text.
    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// The page size, 1 to 100. The API's default is 20.
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.page.limit = Some(limit);
        self
    }

    /// The `next_cursor` of the previous page, unchanged.
    pub fn with_cursor(mut self, cursor: impl Into<String>) -> Self {
        self.page.cursor = Some(cursor.into());
        self
    }
}

/// A person or an address on a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAddress {
    /// The display name, if there is one.
    pub name: Option<String>,
    /// The address.
    pub address: String,
}

/// A message of an agent mailbox, as listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct MessageSummary {
    /// Its id. Opaque; moving the message gives it a new one.
    pub id: String,
    /// The conversation it belongs to.
    pub thread_id: Option<String>,
    /// Its folder.
    pub folder: Folder,
    /// Who it is from.
    pub from: Vec<MailAddress>,
    /// Who it is to.
    pub to: Vec<MailAddress>,
    /// The subject.
    pub subject: String,
    /// Its own `Date` header, as an ISO 8601 string.
    pub date: String,
    /// When it arrived in the mailbox.
    pub received_at: String,
    /// A short extract of the text.
    pub snippet: String,
    /// Its labels.
    pub labels: Vec<String>,
}

/// A web link in a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// The address.
    pub url: String,
    /// The link text.
    pub text: String,
}

/// An attachment of a message, to be fetched with
/// [`MailboxMessages::download_attachment`](crate::MailboxMessages::download_attachment).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct AttachmentInfo {
    /// The attachment's id.
    pub id: String,
    /// Its file name.
    pub filename: String,
    /// Its media type.
    pub content_type: String,
    /// Its size in bytes.
    pub size: u64,
}

/// One message in full. It dereferences to its [`MessageSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// The fields a listing shows.
    #[serde(flatten)]
    pub summary: MessageSummary,
    /// Who is copied.
    pub cc: Vec<MailAddress>,
    /// The plain text body.
    pub text: String,
    /// The HTML body, if the message has one.
    pub html: Option<String>,
    /// Every web link in the message, each once.
    pub links: Vec<Link>,
    /// Its attachments.
    pub attachments: Vec<AttachmentInfo>,
}

impl Deref for Message {
    type Target = MessageSummary;

    fn deref(&self) -> &MessageSummary {
        &self.summary
    }
}

/// A page of messages, newest arrival first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct MessagePage {
    /// The messages.
    #[serde(alias = "data")]
    pub messages: Vec<MessageSummary>,
    /// Pass it as the cursor of the next call. `None` on the last page.
    pub next_cursor: Option<String>,
}

/// A recipient of an agent mailbox message: a bare address, or an address with a name.
///
/// A name that is `None` is sent as `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Recipient {
    /// A bare address.
    Address(String),
    /// An address with a display name.
    Named {
        /// The display name.
        name: Option<String>,
        /// The address.
        address: String,
    },
}

impl Recipient {
    /// An address with a display name.
    pub fn named(name: impl Into<String>, address: impl Into<String>) -> Self {
        Self::Named {
            name: Some(name.into()),
            address: address.into(),
        }
    }
}

impl From<&str> for Recipient {
    fn from(address: &str) -> Self {
        Self::Address(address.to_owned())
    }
}

impl From<String> for Recipient {
    fn from(address: String) -> Self {
        Self::Address(address)
    }
}

/// One recipient or a list of them, for the `to`, `cc` and `bcc` of an [`OutgoingMessage`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct RecipientList(Vec<Recipient>);

impl From<&str> for RecipientList {
    fn from(address: &str) -> Self {
        Self(vec![address.into()])
    }
}

impl From<String> for RecipientList {
    fn from(address: String) -> Self {
        Self(vec![address.into()])
    }
}

impl From<Recipient> for RecipientList {
    fn from(recipient: Recipient) -> Self {
        Self(vec![recipient])
    }
}

impl<R: Into<Recipient>> From<Vec<R>> for RecipientList {
    fn from(recipients: Vec<R>) -> Self {
        Self(recipients.into_iter().map(Into::into).collect())
    }
}

impl<R: Into<Recipient>, const N: usize> From<[R; N]> for RecipientList {
    fn from(recipients: [R; N]) -> Self {
        Self(recipients.into_iter().map(Into::into).collect())
    }
}

/// A message to send from a kept mailbox with
/// [`MailboxMessages::send`](crate::MailboxMessages::send), or a reply in a thread.
///
/// A new message needs a recipient, a subject and a `text` or `html` body. A reply names the message it
/// answers; the subject and recipients may then be left out and default to `Re: <original subject>` and the
/// original's sender. Each of `to`, `cc` and `bcc` holds at most 50.
///
/// ```
/// use prawnwire::{OutgoingMessage, Recipient};
///
/// let new = OutgoingMessage::new()
///     .with_to(["ada@example.com".into(), Recipient::named("Grace Example", "grace@example.org")])
///     .with_subject("Your order")
///     .with_text("Hi, your order shipped today.");
///
/// let reply = OutgoingMessage::reply("aW5ib3g6MTc2NDQ5ODAwMDoxMjM").with_text("Thanks, we are looking into it.");
/// # let _ = (new, reply);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct OutgoingMessage {
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<RecipientList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cc: Option<RecipientList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bcc: Option<RecipientList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<String>,
    // The API calls it `reply_to`. It is the id of a message, not an email header.
    #[serde(rename = "reply_to", skip_serializing_if = "Option::is_none")]
    reply_to_message_id: Option<String>,
}

impl OutgoingMessage {
    /// An empty message to fill in.
    pub fn new() -> Self {
        Self::default()
    }

    /// A reply to the message with this id, in the same mailbox.
    pub fn reply(message_id: impl Into<String>) -> Self {
        Self {
            reply_to_message_id: Some(message_id.into()),
            ..Self::default()
        }
    }

    /// The recipients.
    pub fn with_to(mut self, to: impl Into<RecipientList>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// The copied recipients.
    pub fn with_cc(mut self, cc: impl Into<RecipientList>) -> Self {
        self.cc = Some(cc.into());
        self
    }

    /// The blind copied recipients.
    pub fn with_bcc(mut self, bcc: impl Into<RecipientList>) -> Self {
        self.bcc = Some(bcc.into());
        self
    }

    /// The subject, up to 998 characters.
    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// The plain text body, up to 2 MiB.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The HTML body, up to 2 MiB.
    pub fn with_html(mut self, html: impl Into<String>) -> Self {
        self.html = Some(html.into());
        self
    }
}

/// The receipt of a message the mailbox accepted for delivery. That is not proof it arrived; delivery events
/// come by webhook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct SendReceipt {
    /// The `Message-ID` header, with its angle brackets. Delivery events name the message by it.
    pub message_id: String,
    /// The key of the conversation.
    pub thread_key: String,
    /// Every recipient address including Cc and Bcc, lowercased.
    pub to: Vec<String>,
}

/// The bytes of an attachment.
#[derive(Clone, PartialEq, Eq)]
pub struct AttachmentDownload {
    /// The attachment's bytes.
    pub content: Vec<u8>,
    /// Its `Content-Type`, if the API sent one.
    pub content_type: Option<String>,
    /// Its file name, from `Content-Disposition`, if the API sent one.
    pub filename: Option<String>,
}

impl fmt::Debug for AttachmentDownload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AttachmentDownload")
            .field("content", &format_args!("<{} bytes>", self.content.len()))
            .field("content_type", &self.content_type)
            .field("filename", &self.filename)
            .finish()
    }
}

/// Where a message went when it was moved. Its id changed, and the old id no longer works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// The message's new id.
    pub id: String,
    /// The folder it is in now.
    pub folder: Folder,
}

/// Labels to add to and remove from a message with
/// [`MailboxMessages::set_labels`](crate::MailboxMessages::set_labels). Name at least one label, up to 20 per
/// list. A label is letters, digits, `_`, `.` and `-`, at most 30 characters, starting with a letter or digit.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct LabelChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    add: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remove: Option<Vec<String>>,
}

impl LabelChanges {
    /// No changes yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Labels to add.
    pub fn with_add<S: Into<String>>(mut self, labels: impl IntoIterator<Item = S>) -> Self {
        self.add = Some(labels.into_iter().map(Into::into).collect());
        self
    }

    /// Labels to remove.
    pub fn with_remove<S: Into<String>>(mut self, labels: impl IntoIterator<Item = S>) -> Self {
        self.remove = Some(labels.into_iter().map(Into::into).collect());
        self
    }
}

/// All of a message's labels after a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Labels {
    /// The message's id. It does not change.
    pub id: String,
    /// Its labels now.
    pub labels: Vec<String>,
}

/// A conversation, as listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ThreadSummary {
    /// The conversation's key. Opaque.
    pub id: String,
    /// Its subject.
    pub subject: String,
    /// Who took part.
    pub participants: Vec<MailAddress>,
    /// How many messages it has.
    pub message_count: u64,
    /// When the last one arrived or was sent.
    pub last_message_at: String,
    /// Its labels.
    pub labels: Vec<String>,
    /// A short extract of the latest text.
    pub snippet: String,
}

/// A page of conversations, newest activity first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ThreadPage {
    /// The conversations.
    #[serde(alias = "data")]
    pub threads: Vec<ThreadSummary>,
    /// Pass it as the cursor of the next call. `None` on the last page.
    pub next_cursor: Option<String>,
}

/// One conversation with its messages, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Thread {
    /// The conversation's key. Opaque.
    pub id: String,
    /// Its subject.
    pub subject: String,
    /// Who took part.
    pub participants: Vec<MailAddress>,
    /// How many messages it has.
    pub message_count: u64,
    /// When the last one arrived or was sent.
    pub last_message_at: String,
    /// Its labels.
    pub labels: Vec<String>,
    /// Its messages, oldest first.
    pub messages: Vec<MessageSummary>,
}

/// The allow and block lists of one direction. An entry is an address or a domain; a domain covers its
/// subdomains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleLists {
    /// Only these are let through, when the list is not empty.
    pub allow: Vec<String>,
    /// These are refused.
    pub block: Vec<String>,
}

/// The rules of a mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Who may send to the mailbox.
    pub inbound: RuleLists,
    /// Who the mailbox may send to.
    pub outbound: RuleLists,
}

/// A mailbox's caps, pause switch and rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct Policy {
    /// `true` for a kept mailbox.
    pub can_send: bool,
    /// Whether sending is switched off.
    pub paused: bool,
    /// How many messages it may send a day.
    pub send_daily_cap: u64,
    /// How many it has sent today.
    pub sent_today: u64,
    /// How many replies it may send in one conversation.
    pub thread_reply_cap: u64,
    /// Whether it answers automated mail (the loop guard is off).
    pub reply_to_automated: bool,
    /// Its allow and block lists.
    pub rules: Rules,
}

/// Changes to a mailbox's policy for [`AgentMailboxes::update_policy`](crate::AgentMailboxes::update_policy).
/// Whatever you leave out stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct PolicyChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    send_daily_cap: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_reply_cap: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to_automated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paused: Option<bool>,
}

impl PolicyChanges {
    /// No changes yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Messages it may send a day, 1 to 10000.
    pub fn with_send_daily_cap(mut self, cap: u32) -> Self {
        self.send_daily_cap = Some(cap);
        self
    }

    /// Replies it may send in one conversation, 1 to 1000.
    pub fn with_thread_reply_cap(mut self, cap: u32) -> Self {
        self.thread_reply_cap = Some(cap);
        self
    }

    /// Whether it answers automated mail.
    pub fn with_reply_to_automated(mut self, reply_to_automated: bool) -> Self {
        self.reply_to_automated = Some(reply_to_automated);
        self
    }

    /// Switches sending off or on. A throwaway mailbox cannot be paused.
    pub fn with_paused(mut self, paused: bool) -> Self {
        self.paused = Some(paused);
        self
    }
}

/// The lists of one direction to replace. A list you leave out is kept; an empty list clears it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct RuleListsUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    allow: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<Vec<String>>,
}

impl RuleListsUpdate {
    /// No changes yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the allow list: up to 200 entries of up to 320 characters.
    pub fn with_allow<S: Into<String>>(mut self, entries: impl IntoIterator<Item = S>) -> Self {
        self.allow = Some(entries.into_iter().map(Into::into).collect());
        self
    }

    /// Replaces the block list: up to 200 entries of up to 320 characters.
    pub fn with_block<S: Into<String>>(mut self, entries: impl IntoIterator<Item = S>) -> Self {
        self.block = Some(entries.into_iter().map(Into::into).collect());
        self
    }
}

/// Rules to replace with [`AgentMailboxes::replace_rules`](crate::AgentMailboxes::replace_rules).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct RulesUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    inbound: Option<RuleListsUpdate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outbound: Option<RuleListsUpdate>,
}

impl RulesUpdate {
    /// No changes yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces lists of the rules for mail the mailbox receives.
    pub fn with_inbound(mut self, lists: RuleListsUpdate) -> Self {
        self.inbound = Some(lists);
        self
    }

    /// Replaces lists of the rules for mail the mailbox sends.
    pub fn with_outbound(mut self, lists: RuleListsUpdate) -> Self {
        self.outbound = Some(lists);
        self
    }
}
