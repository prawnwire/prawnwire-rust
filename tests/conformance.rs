//! Runs every case of `cases.json` against a real local HTTP server, with the async and the blocking client.

mod common;

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use common::{cases_file, same, Mock};
use prawnwire::{
    Addresses, Attachment, ClientOptions, ContactUpsert, CreateMailbox, CreateWebhook, Error,
    ErrorCode, FieldValue, Folder, HookEvent, KeyOptions, LabelChanges, ListContacts,
    ListDeliveries, ListEmails, ListMessages, ListSuppressions, MailboxChanges, MessageStream,
    OutgoingMessage, Page, PolicyChanges, RecentContacts, Recipient, RecipientList,
    RuleListsUpdate, RulesUpdate, SendEmail, SendTemplate, Timestamp, WebhookEvent,
};
use serde_json::{json, Value};

/// The shared missing-key message names the Node constructor (`new Prawnwire(apiKey)`). This SDK words it in
/// Rust.
const NODE_MISSING_KEY: &str =
    "No API key. Pass one to new Prawnwire(apiKey) or set the PRAWNWIRE_API_KEY environment variable.";
const RUST_MISSING_KEY: &str =
    "No API key. Pass one to Prawnwire::new(api_key) or set the PRAWNWIRE_API_KEY environment variable.";

/// Cases read and write one process-wide environment variable, so only one runs at a time.
static ENVIRONMENT: Mutex<()> = Mutex::new(());

// Neutral input values -> Rust values

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    input[key]
        .as_str()
        .unwrap_or_else(|| panic!("input.{key} is not a string: {input}"))
}

fn maybe_text<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str)
}

fn maybe_number(input: &Value, key: &str) -> Option<u32> {
    input
        .get(key)
        .and_then(Value::as_u64)
        .map(|number| u32::try_from(number).expect("small number"))
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not an array: {value}"))
        .iter()
        .map(|item| {
            item.as_str()
                .unwrap_or_else(|| panic!("not a string: {item}"))
                .to_owned()
        })
        .collect()
}

fn addresses(value: &Value) -> Addresses {
    match value {
        Value::String(address) => Addresses::from(address.as_str()),
        other => Addresses::from(strings(other)),
    }
}

/// The days since 1970-01-01 of a civil date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// `2026-10-01T09:30:00Z` as a `SystemTime`.
fn parse_datetime(text: &str) -> SystemTime {
    let number = |range: std::ops::Range<usize>| text[range].parse::<i64>().expect("date digits");
    assert!(
        text.ends_with('Z') && text.len() == 20,
        "unsupported $datetime {text}"
    );
    let days = days_from_civil(number(0..4), number(5..7), number(8..10));
    let seconds = days * 86_400 + number(11..13) * 3600 + number(14..16) * 60 + number(17..19);
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).expect("after 1970"))
}

fn timestamp(value: &Value) -> Timestamp {
    match (
        value.as_str(),
        value.get("$datetime").and_then(Value::as_str),
    ) {
        (Some(text), _) => Timestamp::from(text),
        (None, Some(datetime)) => Timestamp::from(parse_datetime(datetime)),
        _ => panic!("not a timestamp: {value}"),
    }
}

fn bytes(value: &Value) -> Vec<u8> {
    STANDARD
        .decode(value["$bytesBase64"].as_str().expect("$bytesBase64"))
        .expect("base64")
}

fn send_email(input: &Value) -> SendEmail {
    let (from, to) = (text(input, "from"), addresses(&input["to"]));
    let mut message = match maybe_text(input, "subject") {
        Some(subject) => SendEmail::new(from, to, subject),
        None => SendEmail::without_subject(from, to),
    };
    if let Some(cc) = input.get("cc") {
        message = message.with_cc(addresses(cc));
    }
    if let Some(bcc) = input.get("bcc") {
        message = message.with_bcc(addresses(bcc));
    }
    if let Some(reply_to) = input.get("replyTo") {
        message = message.with_reply_to(addresses(reply_to));
    }
    if let Some(html) = maybe_text(input, "html") {
        message = message.with_html(html);
    }
    if let Some(body) = maybe_text(input, "text") {
        message = message.with_text(body);
    }
    if let Some(tag) = maybe_text(input, "tag") {
        message = message.with_tag(tag);
    }
    match input.get("headers") {
        Some(Value::Object(map)) => {
            message = message.with_headers(
                map.iter()
                    .map(|(name, value)| (name.as_str(), value.as_str().expect("header"))),
            );
        }
        Some(Value::Array(pairs)) => {
            for pair in pairs {
                message = message.with_header(text(pair, "name"), text(pair, "value"));
            }
        }
        _ => {}
    }
    if let Some(Value::Object(map)) = input.get("metadata") {
        message = message.with_metadata(
            map.iter()
                .map(|(key, value)| (key.as_str(), value.as_str().expect("metadata"))),
        );
    }
    for attachment in input
        .get("attachments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = text(attachment, "filename");
        let mut built = match &attachment["content"] {
            Value::String(base64) => Attachment::from_base64(name, base64.as_str()),
            raw => Attachment::from_bytes(name, bytes(raw)),
        };
        if let Some(content_type) = maybe_text(attachment, "contentType") {
            built = built.with_content_type(content_type);
        }
        if let Some(content_id) = maybe_text(attachment, "contentId") {
            built = built.with_content_id(content_id);
        }
        message = message.with_attachment(built);
    }
    if let Some(track_opens) = input.get("trackOpens").and_then(Value::as_bool) {
        message = message.with_track_opens(track_opens);
    }
    if let Some(stream) = maybe_text(input, "messageStream") {
        message = message.with_message_stream(MessageStream::from(stream));
    }
    message
}

fn list_emails(input: &Value) -> ListEmails {
    let mut filters = ListEmails::new();
    if let Some(count) = maybe_number(input, "count") {
        filters = filters.with_count(count);
    }
    if let Some(offset) = maybe_number(input, "offset") {
        filters = filters.with_offset(offset);
    }
    if let Some(status) = maybe_text(input, "status") {
        filters = filters.with_status(status);
    }
    if let Some(recipient) = maybe_text(input, "recipient") {
        filters = filters.with_recipient(recipient);
    }
    if let Some(from_email) = maybe_text(input, "fromEmail") {
        filters = filters.with_from_email(from_email);
    }
    if let Some(tag) = maybe_text(input, "tag") {
        filters = filters.with_tag(tag);
    }
    if let Some(subject) = maybe_text(input, "subject") {
        filters = filters.with_subject(subject);
    }
    if let Some(from_date) = input.get("fromDate") {
        filters = filters.with_from_date(timestamp(from_date));
    }
    if let Some(to_date) = input.get("toDate") {
        filters = filters.with_to_date(timestamp(to_date));
    }
    if let Some(stream) = maybe_text(input, "messageStream") {
        filters = filters.with_message_stream(MessageStream::from(stream));
    }
    filters
}

fn list_suppressions(input: &Value) -> ListSuppressions {
    let mut filters = ListSuppressions::new();
    if let Some(reason) = maybe_text(input, "reason") {
        filters = filters.with_reason(reason);
    }
    if let Some(origin) = maybe_text(input, "origin") {
        filters = filters.with_origin(origin);
    }
    if let Some(from_date) = input.get("fromDate") {
        filters = filters.with_from_date(timestamp(from_date));
    }
    if let Some(to_date) = input.get("toDate") {
        filters = filters.with_to_date(timestamp(to_date));
    }
    if let Some(address) = maybe_text(input, "emailAddress") {
        filters = filters.with_email_address(address);
    }
    filters
}

fn send_template(input: &Value) -> SendTemplate {
    let (from, to, model) = (
        text(input, "from"),
        addresses(&input["to"]),
        input["templateModel"].clone(),
    );
    let mut message = match input.get("templateId").and_then(Value::as_u64) {
        Some(id) => SendTemplate::with_id(from, to, id, model),
        None => SendTemplate::with_alias(from, to, text(input, "templateAlias"), model),
    };
    if let Some(cc) = input.get("cc") {
        message = message.with_cc(addresses(cc));
    }
    if let Some(bcc) = input.get("bcc") {
        message = message.with_bcc(addresses(bcc));
    }
    if let Some(reply_to) = input.get("replyTo") {
        message = message.with_reply_to(addresses(reply_to));
    }
    if let Some(tag) = maybe_text(input, "tag") {
        message = message.with_tag(tag);
    }
    if let Some(Value::Object(map)) = input.get("headers") {
        for (name, value) in map {
            message = message.with_header(name.as_str(), value.as_str().expect("header"));
        }
    }
    if let Some(Value::Object(map)) = input.get("metadata") {
        message = message.with_metadata(
            map.iter()
                .map(|(key, value)| (key.as_str(), value.as_str().expect("metadata"))),
        );
    }
    for attachment in input
        .get("attachments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let mut built =
            Attachment::from_base64(text(attachment, "filename"), text(attachment, "content"));
        if let Some(content_type) = maybe_text(attachment, "contentType") {
            built = built.with_content_type(content_type);
        }
        if let Some(content_id) = maybe_text(attachment, "contentId") {
            built = built.with_content_id(content_id);
        }
        message = message.with_attachment(built);
    }
    if let Some(stream) = maybe_text(input, "messageStream") {
        message = message.with_message_stream(MessageStream::from(stream));
    }
    if let Some(inline_css) = input.get("inlineCss").and_then(Value::as_bool) {
        message = message.with_inline_css(inline_css);
    }
    message
}

fn contact_upsert(input: &Value) -> ContactUpsert {
    let mut contact = match maybe_text(input, "email") {
        Some(email) => ContactUpsert::new(email),
        None => ContactUpsert::by_user_id(text(input, "userId")),
    };
    if let Some(user_id) = maybe_text(input, "userId") {
        contact = contact.with_user_id(user_id);
    }
    contact = match input.get("language") {
        Some(Value::Null) => contact.clear_language(),
        Some(Value::String(language)) => contact.with_language(language.as_str()),
        _ => contact,
    };
    if let Some(subscribed) = input.get("subscribed").and_then(Value::as_bool) {
        contact = contact.with_subscribed(subscribed);
    }
    contact = match input.get("name") {
        Some(Value::Null) => contact.clear_name(),
        Some(Value::String(name)) => contact.with_name(name.as_str()),
        _ => contact,
    };
    if let Some(Value::Object(fields)) = input.get("fields") {
        for (key, value) in fields {
            let value = match value {
                Value::Null => FieldValue::Null,
                Value::String(text) => FieldValue::Text(text.clone()),
                Value::Number(number) => match number.as_i64() {
                    Some(integer) => FieldValue::Integer(integer),
                    None => FieldValue::Float(number.as_f64().expect("number")),
                },
                other => panic!("unsupported field value {other}"),
            };
            contact = contact.with_field(key.as_str(), value);
        }
    }
    if let Some(tags) = input.get("tags") {
        contact = contact.with_tags(strings(tags));
    }
    if let Some(lists) = input.get("lists") {
        contact = contact.with_lists(strings(lists));
    }
    if let Some(statement) = maybe_text(input, "consentStatement") {
        contact = contact.with_consent_statement(statement);
    }
    contact
}

fn list_contacts(input: &Value) -> ListContacts {
    let mut filters = ListContacts::new();
    if let Some(email) = maybe_text(input, "email") {
        filters = filters.with_email(email);
    }
    if let Some(user_id) = maybe_text(input, "userId") {
        filters = filters.with_user_id(user_id);
    }
    if let Some(limit) = maybe_number(input, "limit") {
        filters = filters.with_limit(limit);
    }
    if let Some(offset) = maybe_number(input, "offset") {
        filters = filters.with_offset(offset);
    }
    if let Some(status) = maybe_text(input, "status") {
        filters = filters.with_status(status);
    }
    if let Some(tag) = maybe_text(input, "tag") {
        filters = filters.with_tag(tag);
    }
    filters
}

fn recent_contacts(input: &Value) -> RecentContacts {
    let recent = RecentContacts::new(text(input, "event"));
    match maybe_number(input, "limit") {
        Some(limit) => recent.with_limit(limit),
        None => recent,
    }
}

fn key_options(input: &Value) -> KeyOptions {
    let mut options = KeyOptions::new();
    if let Some(access) = maybe_text(input, "access") {
        options = options.with_access(access);
    }
    if let Some(days) = maybe_number(input, "days") {
        options = options.with_days(days);
    }
    if let Some(name) = maybe_text(input, "name") {
        options = options.with_name(name);
    }
    options
}

fn create_mailbox(input: &Value) -> CreateMailbox {
    let mut mailbox = CreateMailbox::new(
        text(input, "localPart"),
        text(input, "domain"),
        text(input, "name"),
        text(input, "kind"),
    );
    if let Some(seconds) = maybe_number(input, "expiresIn") {
        mailbox = mailbox.with_expires_in(seconds);
    }
    if let Some(options) = input.get("mailboxKey") {
        mailbox = mailbox.with_mailbox_key(key_options(options));
    }
    mailbox
}

fn page(input: &Value) -> Page {
    let mut page = Page::new();
    if let Some(limit) = maybe_number(input, "limit") {
        page = page.with_limit(limit);
    }
    if let Some(cursor) = maybe_text(input, "cursor") {
        page = page.with_cursor(cursor);
    }
    page
}

fn mailbox_changes(input: &Value) -> MailboxChanges {
    let mut changes = MailboxChanges::new();
    if let Some(name) = maybe_text(input, "name") {
        changes = changes.with_name(name);
    }
    if let Some(seconds) = maybe_number(input, "expiresIn") {
        changes = changes.with_expires_in(seconds);
    }
    changes
}

fn policy_changes(input: &Value) -> PolicyChanges {
    let mut changes = PolicyChanges::new();
    if let Some(cap) = maybe_number(input, "sendDailyCap") {
        changes = changes.with_send_daily_cap(cap);
    }
    if let Some(cap) = maybe_number(input, "threadReplyCap") {
        changes = changes.with_thread_reply_cap(cap);
    }
    if let Some(flag) = input.get("replyToAutomated").and_then(Value::as_bool) {
        changes = changes.with_reply_to_automated(flag);
    }
    if let Some(flag) = input.get("paused").and_then(Value::as_bool) {
        changes = changes.with_paused(flag);
    }
    changes
}

fn rules_update(input: &Value) -> RulesUpdate {
    let lists = |value: &Value| {
        let mut update = RuleListsUpdate::new();
        if let Some(allow) = value.get("allow") {
            update = update.with_allow(strings(allow));
        }
        if let Some(block) = value.get("block") {
            update = update.with_block(strings(block));
        }
        update
    };
    let mut rules = RulesUpdate::new();
    if let Some(inbound) = input.get("inbound") {
        rules = rules.with_inbound(lists(inbound));
    }
    if let Some(outbound) = input.get("outbound") {
        rules = rules.with_outbound(lists(outbound));
    }
    rules
}

fn list_messages(input: &Value) -> ListMessages {
    let mut filters = ListMessages::new();
    if let Some(since) = input.get("since") {
        filters = filters.with_since(timestamp(since));
    }
    if let Some(to) = maybe_text(input, "to") {
        filters = filters.with_to(to);
    }
    if let Some(from) = maybe_text(input, "from") {
        filters = filters.with_from(from);
    }
    if let Some(subject) = maybe_text(input, "subject") {
        filters = filters.with_subject(subject);
    }
    if let Some(limit) = maybe_number(input, "limit") {
        filters = filters.with_limit(limit);
    }
    if let Some(cursor) = maybe_text(input, "cursor") {
        filters = filters.with_cursor(cursor);
    }
    filters
}

fn recipient(value: &Value) -> Recipient {
    match value {
        Value::String(address) => Recipient::Address(address.clone()),
        object => Recipient::Named {
            name: maybe_text(object, "name").map(str::to_owned),
            address: text(object, "address").to_owned(),
        },
    }
}

fn recipients(value: &Value) -> RecipientList {
    match value {
        Value::Array(items) => RecipientList::from(items.iter().map(recipient).collect::<Vec<_>>()),
        single => RecipientList::from(recipient(single)),
    }
}

fn outgoing_message(input: &Value) -> OutgoingMessage {
    let mut message = match maybe_text(input, "replyToMessageId") {
        Some(id) => OutgoingMessage::reply(id),
        None => OutgoingMessage::new(),
    };
    if let Some(to) = input.get("to") {
        message = message.with_to(recipients(to));
    }
    if let Some(cc) = input.get("cc") {
        message = message.with_cc(recipients(cc));
    }
    if let Some(bcc) = input.get("bcc") {
        message = message.with_bcc(recipients(bcc));
    }
    if let Some(subject) = maybe_text(input, "subject") {
        message = message.with_subject(subject);
    }
    if let Some(body) = maybe_text(input, "text") {
        message = message.with_text(body);
    }
    if let Some(html) = maybe_text(input, "html") {
        message = message.with_html(html);
    }
    message
}

fn label_changes(input: &Value) -> LabelChanges {
    let mut changes = LabelChanges::new();
    if let Some(add) = input.get("add") {
        changes = changes.with_add(strings(add));
    }
    if let Some(remove) = input.get("remove") {
        changes = changes.with_remove(strings(remove));
    }
    changes
}

fn create_webhook(input: &Value) -> CreateWebhook {
    let events = strings(&input["events"])
        .into_iter()
        .map(WebhookEvent::from)
        .collect::<Vec<_>>();
    let webhook = CreateWebhook::new(text(input, "url"), events);
    match maybe_text(input, "description") {
        Some(description) => webhook.with_description(description),
        None => webhook,
    }
}

fn list_deliveries(input: &Value) -> ListDeliveries {
    let mut page = ListDeliveries::new();
    if let Some(limit) = maybe_number(input, "limit") {
        page = page.with_limit(limit);
    }
    if let Some(offset) = maybe_number(input, "offset") {
        page = page.with_offset(offset);
    }
    page
}

// Operation names -> SDK calls, once for the async client and once for the blocking one

/// Keys of these objects hold user data or free form documents: their own keys are never renamed.
const VERBATIM: [&str; 21] = [
    "fields",
    "metadata",
    "properties",
    "templateModel",
    "testRenderModel",
    "suggestedTemplateModel",
    "blocks",
    "trigger",
    "config",
    "scope",
    "criteria",
    "rule",
    "style",
    "listBlocks",
    "allBlocks",
    "goal",
    "lanes",
    "steps",
    "lists",
    "event",
    "email",
];

fn snake_name(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_uppercase() {
                vec!['_', c.to_ascii_lowercase()]
            } else {
                vec![c]
            }
        })
        .collect()
}

fn camel_name(name: &str) -> String {
    let mut parts = name.split('_');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |mut out, part| {
        let mut chars = part.chars();
        if let Some(head) = chars.next() {
            out.extend(head.to_uppercase());
            out.push_str(chars.as_str());
        }
        out
    })
}

/// Renames the keys of a neutral value to the snake_case this SDK takes, or back, leaving the verbatim objects alone.
fn rename_keys(value: &Value, to_snake: bool) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| rename_keys(item, to_snake))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| {
                    let camel = if to_snake {
                        key.clone()
                    } else {
                        camel_name(key)
                    };
                    let name = if to_snake {
                        snake_name(key)
                    } else {
                        camel.clone()
                    };
                    let kept = VERBATIM.contains(&camel.as_str());
                    (
                        name,
                        if kept {
                            item.clone()
                        } else {
                            rename_keys(item, to_snake)
                        },
                    )
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The payload of a Templates or Newsletters case: every input but the path parameters, in snake_case. `null` when empty.
fn payload(input: &Value, skip: &[&str]) -> Value {
    let rest: serde_json::Map<String, Value> = input
        .as_object()
        .expect("input")
        .iter()
        .filter(|(key, _)| !skip.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if rest.is_empty() {
        Value::Null
    } else {
        rename_keys(&Value::Object(rest), true)
    }
}

/// The items of a batch case.
fn items(input: &Value, key: &str) -> Vec<Value> {
    input[key]
        .as_array()
        .expect("batch items")
        .iter()
        .map(|item| rename_keys(item, true))
        .collect()
}

/// A generic result in the neutral camelCase form.
fn outg(result: Result<Value, Error>) -> Result<Value, Error> {
    result.map(|value| rename_keys(&value, false))
}

fn out<T: serde::Serialize>(result: Result<T, Error>) -> Result<Value, Error> {
    result.map(|value| serde_json::to_value(value).expect("a result serializes"))
}

/// Defines the function that maps a neutral operation name and input to a call of the client. `$asy` is `async`
/// and `$aw` is `await` for the async client, and both are empty for the blocking one.
macro_rules! dispatcher {
    ($name:ident, $client:ty, [$($asy:ident)?], [$($aw:ident)?]) => {
        #[allow(clippy::redundant_closure_call)]
        $($asy)? fn $name(client: &$client, operation: &str, input: &Value) -> Result<Value, Error> {
            let id = || text(input, "id");
            let address = || text(input, "address");
            match operation {
                "me" => out(client.me() $(.$aw)?),
                "domains.list" => out(client.domains.list() $(.$aw)?),
                "members.list" => out(client.members.list() $(.$aw)?),
                "plans.list" => out(client.plans.list() $(.$aw)?),
                "emails.send" => out(client.emails.send(send_email(input)) $(.$aw)?),
                "emails.sendBatch" => {
                    let messages = input["messages"].as_array().expect("messages").iter().map(send_email).collect();
                    out(client.emails.send_batch(messages) $(.$aw)?)
                }
                "emails.list" => out(client.emails.list(list_emails(input)) $(.$aw)?),
                "emails.get" => out(client.emails.get(id()) $(.$aw)?),
                "suppressions.list" => out(client.suppressions.list(list_suppressions(input)) $(.$aw)?),
                "suppressions.create" => out(client.suppressions.create(addresses(&input["addresses"])) $(.$aw)?),
                "suppressions.delete" => out(client.suppressions.delete(addresses(&input["addresses"])) $(.$aw)?),
                "contacts.upsert" => out(client.contacts.upsert(contact_upsert(input)) $(.$aw)?),
                "contacts.list" => out(client.contacts.list(list_contacts(input)) $(.$aw)?),
                "contacts.recent" => out(client.contacts.recent(recent_contacts(input)) $(.$aw)?),
                "contacts.get" => out(client.contacts.get(text(input, "contactId")) $(.$aw)?),
                "contacts.addTag" => match maybe_text(input, "userId") {
                    Some(user) => out(client.contacts.add_tag_for_user(user, text(input, "tag")) $(.$aw)?),
                    None => out(client.contacts.add_tag(text(input, "email"), text(input, "tag")) $(.$aw)?),
                },
                "contacts.removeTag" => match maybe_text(input, "userId") {
                    Some(user) => out(client.contacts.remove_tag_for_user(user, text(input, "tag")) $(.$aw)?),
                    None => out(client.contacts.remove_tag(text(input, "email"), text(input, "tag")) $(.$aw)?),
                },
                "emails.sendWithTemplate" => out(client.emails.send_with_template(send_template(input)) $(.$aw)?),
                "emails.sendBatchWithTemplates" => {
                    let messages = input["messages"].as_array().expect("messages").iter().map(send_template).collect();
                    out(client.emails.send_batch_with_templates(messages) $(.$aw)?)
                }
                "lists.list" => out(client.lists.list() $(.$aw)?),
                "fields.list" => out(client.fields.list() $(.$aw)?),
                "tags.list" => out(client.tags.list() $(.$aw)?),
                "hooks.create" => out(
                    client.hooks.create(HookEvent::from(text(input, "event")), text(input, "targetUrl")) $(.$aw)?
                ),
                "hooks.delete" => out(client.hooks.delete(text(input, "hookId")) $(.$aw)?),
                "agentMailboxes.create" => out(client.agent_mailboxes.create(create_mailbox(input)) $(.$aw)?),
                "agentMailboxes.list" => out(client.agent_mailboxes.list(page(input)) $(.$aw)?),
                "agentMailboxes.get" => out(client.agent_mailboxes.get(address()) $(.$aw)?),
                "agentMailboxes.update" => {
                    out(client.agent_mailboxes.update(address(), mailbox_changes(&input["changes"])) $(.$aw)?)
                }
                "agentMailboxes.delete" => out(client.agent_mailboxes.delete(address()) $(.$aw)?),
                "agentMailboxes.createKey" => {
                    let options = input.get("options").map(key_options).unwrap_or_default();
                    out(client.agent_mailboxes.create_key(address(), options) $(.$aw)?)
                }
                "agentMailboxes.getPolicy" => out(client.agent_mailboxes.get_policy(address()) $(.$aw)?),
                "agentMailboxes.updatePolicy" => out(
                    client.agent_mailboxes.update_policy(address(), policy_changes(&input["changes"])) $(.$aw)?
                ),
                "agentMailboxes.replaceRules" => out(
                    client.agent_mailboxes.replace_rules(address(), rules_update(&input["rules"])) $(.$aw)?
                ),
                "agentMailboxes.messages.list" => out(
                    client.agent_mailboxes.messages.list(address(), list_messages(input)) $(.$aw)?
                ),
                "agentMailboxes.messages.get" => out(client.agent_mailboxes.messages.get(address(), id()) $(.$aw)?),
                "agentMailboxes.messages.send" => out(
                    client.agent_mailboxes.messages.send(address(), outgoing_message(input)) $(.$aw)?
                ),
                "agentMailboxes.messages.downloadAttachment" => client
                    .agent_mailboxes
                    .messages
                    .download_attachment(address(), id(), text(input, "attachmentId"))
                    $(.$aw)?
                    .map(|download| {
                        json!({
                            "contentBase64": STANDARD.encode(&download.content),
                            "contentType": download.content_type,
                            "filename": download.filename,
                        })
                    }),
                "agentMailboxes.messages.move" => out(
                    client.agent_mailboxes.messages.move_to(address(), id(), Folder::from(text(input, "folder")))
                        $(.$aw)?
                ),
                "agentMailboxes.messages.setLabels" => out(
                    client.agent_mailboxes.messages.set_labels(address(), id(), label_changes(&input["changes"]))
                        $(.$aw)?
                ),
                "agentMailboxes.threads.list" => out(client.agent_mailboxes.threads.list(address(), page(input)) $(.$aw)?),
                "agentMailboxes.threads.get" => {
                    out(client.agent_mailboxes.threads.get(address(), text(input, "threadId")) $(.$aw)?)
                }
                "agentWebhooks.create" => out(client.agent_webhooks.create(create_webhook(input)) $(.$aw)?),
                "agentWebhooks.list" => out(client.agent_webhooks.list() $(.$aw)?),
                "agentWebhooks.get" => out(client.agent_webhooks.get(id()) $(.$aw)?),
                "agentWebhooks.delete" => out(client.agent_webhooks.delete(id()) $(.$aw)?),
                "agentWebhooks.deliveries" => {
                    out(client.agent_webhooks.deliveries(id(), list_deliveries(input)) $(.$aw)?)
                }
                "agentWebhooks.test" => out(client.agent_webhooks.test(id()) $(.$aw)?),
                "agentWebhooks.resend" => {
                    out(client.agent_webhooks.resend(id(), text(input, "deliveryId")) $(.$aw)?)
                }
                "templates.list" => outg(client.templates.list(payload(input, &[])) $(.$aw)?),
                "templates.create" => outg(client.templates.create(payload(input, &[])) $(.$aw)?),
                "templates.validate" => outg(client.templates.validate(payload(input, &[])) $(.$aw)?),
                "templates.stats" => outg(client.templates.stats(text(input, "templateIdOrAlias")) $(.$aw)?),
                "templates.get" => outg(client.templates.get(text(input, "templateIdOrAlias")) $(.$aw)?),
                "templates.edit" => outg(client.templates.edit(text(input, "templateIdOrAlias"), payload(input, &["templateIdOrAlias"])) $(.$aw)?),
                "templates.delete" => outg(client.templates.delete(text(input, "templateIdOrAlias")) $(.$aw)?),
                "suppressions.settings" => outg(client.suppressions.settings(text(input, "stream")) $(.$aw)?),
                "suppressions.updateSettings" => outg(client.suppressions.update_settings(text(input, "stream"), payload(input, &["stream"])) $(.$aw)?),
                "contacts.batch" => outg(client.contacts.batch(items(input, "contacts")) $(.$aw)?),
                "contacts.delete" => outg(client.contacts.delete(payload(input, &[])) $(.$aw)?),
                "contacts.suppression" => outg(client.contacts.suppression(payload(input, &[])) $(.$aw)?),
                "contacts.suppressionRemove" => outg(client.contacts.suppression_remove(payload(input, &[])) $(.$aw)?),
                "events.send" => outg(client.events.send(payload(input, &[])) $(.$aw)?),
                "events.batch" => outg(client.events.batch(items(input, "events")) $(.$aw)?),
                "events.names" => outg(client.events.names() $(.$aw)?),
                "events.declare" => outg(client.events.declare(payload(input, &[])) $(.$aw)?),
                "lists.create" => outg(client.lists.create(payload(input, &[])) $(.$aw)?),
                "fields.create" => outg(client.fields.create(payload(input, &[])) $(.$aw)?),
                "fields.delete" => outg(client.fields.delete(text(input, "key")) $(.$aw)?),
                "sendingAddresses.list" => outg(client.sending_addresses.list() $(.$aw)?),
                "campaigns.list" => outg(client.campaigns.list(payload(input, &[])) $(.$aw)?),
                "campaigns.create" => outg(client.campaigns.create(payload(input, &[])) $(.$aw)?),
                "campaigns.get" => outg(client.campaigns.get(text(input, "campaignId")) $(.$aw)?),
                "campaigns.update" => outg(client.campaigns.update(text(input, "campaignId"), payload(input, &["campaignId"])) $(.$aw)?),
                "campaigns.duplicate" => outg(client.campaigns.duplicate(text(input, "campaignId")) $(.$aw)?),
                "campaigns.submit" => outg(client.campaigns.submit(text(input, "campaignId"), payload(input, &["campaignId"])) $(.$aw)?),
                "campaigns.schedule" => outg(client.campaigns.schedule(text(input, "campaignId"), payload(input, &["campaignId"])) $(.$aw)?),
                "campaigns.pause" => outg(client.campaigns.pause(text(input, "campaignId")) $(.$aw)?),
                "campaigns.resume" => outg(client.campaigns.resume(text(input, "campaignId")) $(.$aw)?),
                "campaigns.cancel" => outg(client.campaigns.cancel(text(input, "campaignId")) $(.$aw)?),
                "campaigns.report" => outg(client.campaigns.report(text(input, "campaignId")) $(.$aw)?),
                "flows.list" => outg(client.flows.list(payload(input, &[])) $(.$aw)?),
                "flows.create" => outg(client.flows.create(payload(input, &[])) $(.$aw)?),
                "flows.get" => outg(client.flows.get(text(input, "flowId")) $(.$aw)?),
                "flows.update" => outg(client.flows.update(text(input, "flowId"), payload(input, &["flowId"])) $(.$aw)?),
                "flows.duplicate" => outg(client.flows.duplicate(text(input, "flowId")) $(.$aw)?),
                "flows.turnOn" => outg(client.flows.turn_on(text(input, "flowId")) $(.$aw)?),
                "flows.turnOff" => outg(client.flows.turn_off(text(input, "flowId")) $(.$aw)?),
                "flows.pause" => outg(client.flows.pause(text(input, "flowId")) $(.$aw)?),
                "flows.resume" => outg(client.flows.resume(text(input, "flowId")) $(.$aw)?),
                "flows.stop" => outg(client.flows.stop(text(input, "flowId")) $(.$aw)?),
                "flows.backfill" => outg(client.flows.backfill(text(input, "flowId"), payload(input, &["flowId"])) $(.$aw)?),
                "flows.report" => outg(client.flows.report(text(input, "flowId")) $(.$aw)?),
                "lists.get" => outg(client.lists.get(text(input, "listId")) $(.$aw)?),
                "lists.update" => outg(client.lists.update(text(input, "listId"), payload(input, &["listId"])) $(.$aw)?),
                "lists.delete" => outg(client.lists.delete(text(input, "listId")) $(.$aw)?),
                "segments.list" => outg(client.segments.list(payload(input, &[])) $(.$aw)?),
                "segments.create" => outg(client.segments.create(payload(input, &[])) $(.$aw)?),
                "segments.count" => outg(client.segments.count(payload(input, &[])) $(.$aw)?),
                "segments.update" => outg(client.segments.update(text(input, "segmentId"), payload(input, &["segmentId"])) $(.$aw)?),
                "segments.delete" => outg(client.segments.delete(text(input, "segmentId")) $(.$aw)?),
                "forms.list" => outg(client.forms.list() $(.$aw)?),
                "forms.create" => outg(client.forms.create(payload(input, &[])) $(.$aw)?),
                "forms.update" => outg(client.forms.update(text(input, "formId"), payload(input, &["formId"])) $(.$aw)?),
                "forms.delete" => outg(client.forms.delete(text(input, "formId")) $(.$aw)?),
                "goals.list" => outg(client.goals.list() $(.$aw)?),
                "goals.create" => outg(client.goals.create(payload(input, &[])) $(.$aw)?),
                "goals.update" => outg(client.goals.update(text(input, "goalId"), payload(input, &["goalId"])) $(.$aw)?),
                "goals.delete" => outg(client.goals.delete(text(input, "goalId")) $(.$aw)?),
                "folders.list" => outg(client.folders.list(payload(input, &[])) $(.$aw)?),
                "folders.create" => outg(client.folders.create(payload(input, &[])) $(.$aw)?),
                "folders.rename" => outg(client.folders.rename(text(input, "folderId"), payload(input, &["folderId"])) $(.$aw)?),
                "folders.delete" => outg(client.folders.delete(text(input, "folderId")) $(.$aw)?),
                "folders.move" => outg(client.folders.move_to(payload(input, &[])) $(.$aw)?),
                "campaigns.attachGoal" => outg(client.campaigns.attach_goal(text(input, "campaignId"), payload(input, &["campaignId"])) $(.$aw)?),
                "newsletters.render" => outg(client.newsletters.render(payload(input, &[])) $(.$aw)?),
                "newsletters.check" => outg(client.newsletters.check(payload(input, &[])) $(.$aw)?),
                "newsletters.test" => outg(client.newsletters.test(payload(input, &[])) $(.$aw)?),
                "themes.list" => outg(client.themes.list() $(.$aw)?),
                "themes.create" => outg(client.themes.create(payload(input, &[])) $(.$aw)?),
                "themes.update" => outg(client.themes.update(text(input, "themeId"), payload(input, &["themeId"])) $(.$aw)?),
                "themes.delete" => outg(client.themes.delete(text(input, "themeId")) $(.$aw)?),
                "themes.setDefault" => outg(client.themes.set_default(text(input, "themeId")) $(.$aw)?),
                "components.list" => outg(client.components.list(payload(input, &[])) $(.$aw)?),
                "components.create" => outg(client.components.create(payload(input, &[])) $(.$aw)?),
                "components.get" => outg(client.components.get(text(input, "componentId")) $(.$aw)?),
                "components.update" => outg(client.components.update(text(input, "componentId"), payload(input, &["componentId"])) $(.$aw)?),
                "components.delete" => outg(client.components.delete(text(input, "componentId")) $(.$aw)?),
                "footers.list" => outg(client.footers.list() $(.$aw)?),
                "footers.create" => outg(client.footers.create(payload(input, &[])) $(.$aw)?),
                "footers.update" => outg(client.footers.update(text(input, "footerId"), payload(input, &["footerId"])) $(.$aw)?),
                "footers.delete" => outg(client.footers.delete(text(input, "footerId")) $(.$aw)?),
                "footers.setDefault" => outg(client.footers.set_default(text(input, "footerId")) $(.$aw)?),
                "lists.setFooter" => outg(client.lists.set_footer(text(input, "listId"), payload(input, &["listId"])) $(.$aw)?),
                "assets.list" => outg(client.assets.list(payload(input, &[])) $(.$aw)?),
                "assets.upload" => outg(client.assets.upload(payload(input, &[])) $(.$aw)?),
                "assets.update" => outg(client.assets.update(text(input, "assetId"), payload(input, &["assetId"])) $(.$aw)?),
                "assets.delete" => outg(client.assets.delete(text(input, "assetId")) $(.$aw)?),
                other => panic!("the harness has no mapping for the operation {other}"),
            }
        }
    };
}

dispatcher!(call_async, prawnwire::Prawnwire, [async], [await]);
dispatcher!(call_blocking, prawnwire::blocking::Prawnwire, [], []);

// Running and checking a case

/// What a case needs to build its client.
struct Setup {
    key: Option<String>,
    options: ClientOptions,
}

fn setup(case: &Value, constants: &Value, base_url: &str) -> Setup {
    let client = case.get("client").cloned().unwrap_or_else(|| json!({}));
    let key = match client.get("apiKey") {
        None => Some(
            constants["apiKey"]
                .as_str()
                .expect("constants.apiKey")
                .to_owned(),
        ),
        Some(Value::Null) => None,
        Some(key) => Some(key.as_str().expect("apiKey").to_owned()),
    };
    let mut options = ClientOptions::new().base_url(
        client
            .get("baseUrl")
            .and_then(Value::as_str)
            .unwrap_or("{MOCK_BASE}")
            .replace("{MOCK_BASE}", base_url),
    );
    if let Some(millis) = client.get("timeoutMs").and_then(Value::as_u64) {
        options = options.timeout(Duration::from_millis(millis));
    }
    Setup { key, options }
}

fn expected_requests(case: &Value) -> usize {
    let default = usize::from(case["operation"] != "client.construct");
    case["expect"]
        .get("requestCount")
        .and_then(Value::as_u64)
        .map_or(default, |count| count as usize)
}

fn check_error(expected: &Value, error: &Error) -> Result<(), String> {
    if u64::from(error.status) != expected["status"].as_u64().expect("status") {
        return Err(format!("status {} != {}", error.status, expected["status"]));
    }
    let code_matches = match (&error.code, &expected["code"]) {
        (ErrorCode::Number(actual), Value::Number(wanted)) => wanted.as_i64() == Some(*actual),
        (ErrorCode::Text(actual), Value::String(wanted)) => actual == wanted,
        _ => false,
    };
    if !code_matches {
        return Err(format!("code {:?} != {}", error.code, expected["code"]));
    }
    let wanted = expected["message"].as_str().expect("message");
    let wanted = if wanted == NODE_MISSING_KEY {
        RUST_MISSING_KEY
    } else {
        wanted
    };
    let message_ok = if expected.get("messageExact") == Some(&Value::Bool(false)) {
        error.message.starts_with(wanted)
    } else {
        error.message == wanted
    };
    if !message_ok {
        return Err(format!("message {:?} != {wanted:?}", error.message));
    }
    if error.retry_after != expected["retryAfter"].as_u64() {
        return Err(format!(
            "retry_after {:?} != {}",
            error.retry_after, expected["retryAfter"]
        ));
    }
    if error.to_string() != error.message {
        return Err("Display is not the message".to_owned());
    }
    Ok(())
}

fn check(
    case: &Value,
    outcome: Result<Value, Error>,
    count: usize,
    mismatches: &[String],
) -> Result<(), String> {
    if !mismatches.is_empty() {
        return Err(format!("the mock saw a different request: {mismatches:?}"));
    }
    if count != expected_requests(case) {
        return Err(format!(
            "{count} requests, expected {}",
            expected_requests(case)
        ));
    }
    let expect = &case["expect"];
    match (outcome, expect.get("error"), expect.get("result")) {
        (Err(error), Some(expected), _) => check_error(expected, &error),
        (Err(error), None, _) => Err(format!("unexpected error {error:?}")),
        (Ok(value), Some(_), _) => Err(format!("expected an error, got {value}")),
        (Ok(value), None, Some(expected)) => {
            if !same(&value, expected) {
                return Err(format!("result {value} != {expected}"));
            }
            for key in expect
                .get("absentKeys")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if value.get(key.as_str().expect("absent key")).is_some() {
                    return Err(format!("{key} should be absent"));
                }
            }
            Ok(())
        }
        (Ok(_), None, None) => Err("the case expects neither a result nor an error".to_owned()),
    }
}

/// Runs every case through `execute` and returns the ids of the cases that ran and the failures.
fn run_suite(
    execute: &dyn Fn(&Value, &Value, &str) -> Result<Value, Error>,
) -> (Vec<String>, Vec<String>) {
    let file = cases_file();
    let constants = &file["constants"];
    let mock = Mock::start();
    let (mut executed, mut failures) = (Vec::new(), Vec::new());
    for case in file["cases"].as_array().expect("cases") {
        let id = case["id"].as_str().expect("id").to_owned();
        let _environment = ENVIRONMENT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::env::remove_var("PRAWNWIRE_API_KEY");
        for (name, value) in case["client"]["env"].as_object().into_iter().flatten() {
            std::env::set_var(name, value.as_str().expect("env value"));
        }
        mock.arm(
            Some(case["request"].clone()).filter(|request| !request.is_null()),
            Some(case["response"].clone()).filter(|response| !response.is_null()),
        );
        let outcome = execute(case, constants, &mock.base_url());
        let (count, mismatches) = mock.finish(expected_requests(case));
        std::env::remove_var("PRAWNWIRE_API_KEY");
        executed.push(id.clone());
        if let Err(reason) = check(case, outcome, count, &mismatches) {
            failures.push(format!(
                "{id} ({}): {reason}",
                case["description"].as_str().unwrap_or_default()
            ));
        }
    }
    (executed, failures)
}

fn report(mode: &str, executed: &[String], failures: &[String]) -> Vec<String> {
    let file = cases_file();
    let total = file["cases"].as_array().expect("cases").len();
    let mut problems: Vec<String> = failures
        .iter()
        .map(|failure| format!("[{mode}] {failure}"))
        .collect();
    if executed.len() != total || executed.iter().collect::<HashSet<_>>().len() != total {
        problems.push(format!("[{mode}] ran {} of {total} cases", executed.len()));
    }
    problems
}

#[test]
fn every_case_passes_with_the_async_and_the_blocking_client() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let (async_ran, async_failed) = run_suite(&|case, constants, base_url| {
        let Setup { key, options } = setup(case, constants, base_url);
        runtime.block_on(async {
            let client = prawnwire::Prawnwire::with_options(key.as_deref(), options)?;
            if case["operation"] == "client.construct" {
                return Ok(Value::Null);
            }
            call_async(
                &client,
                case["operation"].as_str().expect("operation"),
                &case["input"],
            )
            .await
        })
    });
    let (blocking_ran, blocking_failed) = run_suite(&|case, constants, base_url| {
        let Setup { key, options } = setup(case, constants, base_url);
        let client = prawnwire::blocking::Prawnwire::with_options(key.as_deref(), options)?;
        if case["operation"] == "client.construct" {
            return Ok(Value::Null);
        }
        call_blocking(
            &client,
            case["operation"].as_str().expect("operation"),
            &case["input"],
        )
    });

    let mut problems = report("async", &async_ran, &async_failed);
    problems.extend(report("blocking", &blocking_ran, &blocking_failed));
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}
