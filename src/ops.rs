//! The 46 operations of the API, each described as a [`Request`]. The async and blocking clients send them.

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::Result;
use crate::request::{data, discard, json, segment, RawResponse, Request};
use crate::types::*;

/// The path of a mailbox: `/agent-mailboxes/{address}`.
fn mailbox_path(address: &str) -> String {
    format!("/agent-mailboxes/{}", segment(address))
}

/// The path of a message: `/agent-mailboxes/{address}/messages/{id}`.
fn message_path(address: &str, id: &str) -> String {
    format!("{}/messages/{}", mailbox_path(address), segment(id))
}

fn number(value: Option<u32>) -> Option<String> {
    value.map(|value| value.to_string())
}

fn timestamp(value: Option<&Timestamp>) -> Option<String> {
    value.map(|value| value.as_str().to_owned())
}

// Account

pub(crate) fn me() -> Result<Request<Me>> {
    Ok(Request::new(Method::GET, "/me".into(), json::<Me>))
}

pub(crate) fn domains_list() -> Result<Request<Vec<Domain>>> {
    Ok(Request::new(
        Method::GET,
        "/domains".into(),
        data::<Vec<Domain>>,
    ))
}

pub(crate) fn members_list() -> Result<Request<Vec<Member>>> {
    Ok(Request::new(
        Method::GET,
        "/members".into(),
        data::<Vec<Member>>,
    ))
}

pub(crate) fn plans_list() -> Result<Request<PlanList>> {
    Ok(Request::new(Method::GET, "/plans".into(), json::<PlanList>))
}

// Sending and activity

pub(crate) fn emails_send(message: SendEmail) -> Result<Request<SendResult>> {
    Request::new(Method::POST, "/email".into(), json::<SendResult>).json_body(&message)
}

pub(crate) fn emails_send_batch(messages: Vec<SendEmail>) -> Result<Request<Vec<BatchResult>>> {
    Request::new(
        Method::POST,
        "/email/batch".into(),
        json::<Vec<BatchResult>>,
    )
    .json_body(&messages)
}

pub(crate) fn emails_send_with_template(message: SendTemplate) -> Result<Request<SendResult>> {
    Request::new(
        Method::POST,
        "/email/withTemplate".into(),
        json::<SendResult>,
    )
    .json_body(&message)
}

pub(crate) fn emails_send_batch_with_templates(
    messages: Vec<SendTemplate>,
) -> Result<Request<Vec<BatchResult>>> {
    Request::new(
        Method::POST,
        "/email/batchWithTemplates".into(),
        json::<Vec<BatchResult>>,
    )
    .json_body(&json!({ "Messages": messages }))
}

pub(crate) fn emails_list(filters: ListEmails) -> Result<Request<EmailPage>> {
    Ok(
        Request::new(Method::GET, "/messages/outbound".into(), json::<EmailPage>)
            .query("count", number(filters.count))
            .query("offset", number(filters.offset))
            .query("status", filters.status.map(|status| status.to_string()))
            .query("recipient", filters.recipient)
            .query("fromemail", filters.from_email)
            .query("tag", filters.tag)
            .query("subject", filters.subject)
            .query("fromdate", timestamp(filters.from_date.as_ref()))
            .query("todate", timestamp(filters.to_date.as_ref()))
            .query(
                "messagestream",
                filters.message_stream.map(|stream| stream.to_string()),
            ),
    )
}

pub(crate) fn emails_get(id: &str) -> Result<Request<EmailDetails>> {
    Ok(Request::new(
        Method::GET,
        format!("/messages/outbound/{}/details", segment(id)),
        json::<EmailDetails>,
    ))
}

// Suppressions

/// Parses the `{"Suppressions": [...]}` envelope of the suppression routes.
fn suppressions_of<T: DeserializeOwned>(raw: &RawResponse) -> Result<Vec<T>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Envelope<T> {
        suppressions: Vec<T>,
    }
    json::<Envelope<T>>(raw).map(|envelope| envelope.suppressions)
}

/// The body of a request to add or remove suppressions: `{"Suppressions": [{"EmailAddress": ...}]}`.
fn suppression_body(addresses: &Addresses) -> impl Serialize {
    json!({ "Suppressions": addresses.iter().map(|address| json!({ "EmailAddress": address })).collect::<Vec<_>>() })
}

pub(crate) fn suppressions_list(filters: ListSuppressions) -> Result<Request<Vec<Suppression>>> {
    Ok(Request::new(
        Method::GET,
        "/message-streams/outbound/suppressions/dump".into(),
        suppressions_of::<Suppression>,
    )
    .query(
        "SuppressionReason",
        filters.reason.map(|reason| reason.to_string()),
    )
    .query("Origin", filters.origin.map(|origin| origin.to_string()))
    .query("fromdate", timestamp(filters.from_date.as_ref()))
    .query("todate", timestamp(filters.to_date.as_ref()))
    .query("EmailAddress", filters.email_address))
}

pub(crate) fn suppressions_create(
    addresses: impl Into<Addresses>,
) -> Result<Request<Vec<SuppressionResult>>> {
    Request::new(
        Method::POST,
        "/message-streams/outbound/suppressions".into(),
        suppressions_of::<SuppressionResult>,
    )
    .json_body(&suppression_body(&addresses.into()))
}

pub(crate) fn suppressions_delete(
    addresses: impl Into<Addresses>,
) -> Result<Request<Vec<SuppressionResult>>> {
    Request::new(
        Method::POST,
        "/message-streams/outbound/suppressions/delete".into(),
        suppressions_of::<SuppressionResult>,
    )
    .json_body(&suppression_body(&addresses.into()))
}

// Newsletters

pub(crate) fn contacts_upsert(contact: ContactUpsert) -> Result<Request<UpsertResult>> {
    Request::new(Method::POST, "/contacts".into(), json::<UpsertResult>).json_body(&contact)
}

pub(crate) fn contacts_list(filters: ListContacts) -> Result<Request<ContactPage>> {
    Ok(
        Request::new(Method::GET, "/contacts".into(), json::<ContactPage>)
            .query("email", filters.email)
            .query("user_id", filters.user_id)
            .query("limit", number(filters.limit))
            .query("offset", number(filters.offset))
            .query("status", filters.status.map(|status| status.to_string()))
            .query("tag", filters.tag),
    )
}

pub(crate) fn contacts_recent(recent: RecentContacts) -> Result<Request<Vec<Contact>>> {
    Ok(
        Request::new(Method::GET, "/contacts/recent".into(), data::<Vec<Contact>>)
            .query("event", Some(recent.event.to_string()))
            .query("limit", number(recent.limit)),
    )
}

pub(crate) fn contacts_get(contact_id: &str) -> Result<Request<Contact>> {
    Ok(Request::new(
        Method::GET,
        format!("/contacts/{}", segment(contact_id)),
        data::<Contact>,
    ))
}

pub(crate) fn contacts_add_tag(email: &str, tag: &str) -> Result<Request<Contact>> {
    Request::new(Method::POST, "/contacts/tags".into(), data::<Contact>)
        .json_body(&json!({ "email": email, "tag": tag }))
}

pub(crate) fn contacts_add_tag_for_user(user_id: &str, tag: &str) -> Result<Request<Contact>> {
    Request::new(Method::POST, "/contacts/tags".into(), data::<Contact>)
        .json_body(&json!({ "user_id": user_id, "tag": tag }))
}

pub(crate) fn contacts_remove_tag_for_user(user_id: &str, tag: &str) -> Result<Request<Contact>> {
    Request::new(
        Method::POST,
        "/contacts/tags/remove".into(),
        data::<Contact>,
    )
    .json_body(&json!({ "user_id": user_id, "tag": tag }))
}

pub(crate) fn contacts_remove_tag(email: &str, tag: &str) -> Result<Request<Contact>> {
    Request::new(
        Method::POST,
        "/contacts/tags/remove".into(),
        data::<Contact>,
    )
    .json_body(&json!({ "email": email, "tag": tag }))
}

pub(crate) fn lists_list() -> Result<Request<Vec<ContactList>>> {
    Ok(Request::new(
        Method::GET,
        "/lists".into(),
        data::<Vec<ContactList>>,
    ))
}

pub(crate) fn fields_list() -> Result<Request<Vec<ContactField>>> {
    Ok(Request::new(
        Method::GET,
        "/fields".into(),
        data::<Vec<ContactField>>,
    ))
}

pub(crate) fn tags_list() -> Result<Request<Vec<TagCount>>> {
    Ok(Request::new(
        Method::GET,
        "/tags".into(),
        data::<Vec<TagCount>>,
    ))
}

pub(crate) fn hooks_create(event: HookEvent, target_url: &str) -> Result<Request<Hook>> {
    Request::new(Method::POST, "/hooks".into(), data::<Hook>)
        .json_body(&json!({ "event": event, "target_url": target_url }))
}

pub(crate) fn hooks_delete(hook_id: &str) -> Result<Request<()>> {
    Ok(Request::new(
        Method::DELETE,
        format!("/hooks/{}", segment(hook_id)),
        discard,
    ))
}

// Agent mailboxes

pub(crate) fn agent_mailboxes_create(mailbox: CreateMailbox) -> Result<Request<CreatedMailbox>> {
    Request::new(
        Method::POST,
        "/agent-mailboxes".into(),
        json::<CreatedMailbox>,
    )
    .json_body(&mailbox)
}

pub(crate) fn agent_mailboxes_list(page: Page) -> Result<Request<MailboxPage>> {
    Ok(
        Request::new(Method::GET, "/agent-mailboxes".into(), json::<MailboxPage>)
            .query("limit", number(page.limit))
            .query("cursor", page.cursor),
    )
}

pub(crate) fn agent_mailboxes_get(address: &str) -> Result<Request<Mailbox>> {
    Ok(Request::new(
        Method::GET,
        mailbox_path(address),
        json::<Mailbox>,
    ))
}

pub(crate) fn agent_mailboxes_update(
    address: &str,
    changes: MailboxChanges,
) -> Result<Request<Mailbox>> {
    Request::new(Method::PATCH, mailbox_path(address), json::<Mailbox>).json_body(&changes)
}

pub(crate) fn agent_mailboxes_delete(address: &str) -> Result<Request<Mailbox>> {
    Ok(Request::new(
        Method::DELETE,
        mailbox_path(address),
        json::<Mailbox>,
    ))
}

pub(crate) fn agent_mailboxes_create_key(
    address: &str,
    options: KeyOptions,
) -> Result<Request<MailboxKey>> {
    // The API refuses a request without a JSON body, so `{}` goes out even when every option is left out.
    Request::new(
        Method::POST,
        format!("{}/keys", mailbox_path(address)),
        json::<MailboxKey>,
    )
    .json_body(&options)
}

pub(crate) fn agent_mailboxes_get_policy(address: &str) -> Result<Request<Policy>> {
    Ok(Request::new(
        Method::GET,
        format!("{}/policy", mailbox_path(address)),
        json::<Policy>,
    ))
}

pub(crate) fn agent_mailboxes_update_policy(
    address: &str,
    changes: PolicyChanges,
) -> Result<Request<Policy>> {
    Request::new(
        Method::PATCH,
        format!("{}/policy", mailbox_path(address)),
        json::<Policy>,
    )
    .json_body(&changes)
}

pub(crate) fn agent_mailboxes_replace_rules(
    address: &str,
    rules: RulesUpdate,
) -> Result<Request<Policy>> {
    Request::new(
        Method::PUT,
        format!("{}/rules", mailbox_path(address)),
        json::<Policy>,
    )
    .json_body(&rules)
}

// Agent mail

pub(crate) fn messages_list(address: &str, filters: ListMessages) -> Result<Request<MessagePage>> {
    Ok(Request::new(
        Method::GET,
        format!("{}/messages", mailbox_path(address)),
        json::<MessagePage>,
    )
    .query("since", timestamp(filters.since.as_ref()))
    .query("to", filters.to)
    .query("from", filters.from)
    .query("subject", filters.subject)
    .query("limit", number(filters.page.limit))
    .query("cursor", filters.page.cursor))
}

pub(crate) fn messages_get(address: &str, id: &str) -> Result<Request<Message>> {
    Ok(Request::new(
        Method::GET,
        message_path(address, id),
        json::<Message>,
    ))
}

pub(crate) fn messages_send(
    address: &str,
    message: OutgoingMessage,
) -> Result<Request<SendReceipt>> {
    Request::new(
        Method::POST,
        format!("{}/messages", mailbox_path(address)),
        json::<SendReceipt>,
    )
    .json_body(&message)
}

pub(crate) fn messages_download_attachment(
    address: &str,
    id: &str,
    attachment_id: &str,
) -> Result<Request<AttachmentDownload>> {
    Ok(Request::new(
        Method::GET,
        format!(
            "{}/attachments/{}",
            message_path(address, id),
            segment(attachment_id)
        ),
        attachment,
    )
    .accept("*/*"))
}

pub(crate) fn messages_move(address: &str, id: &str, folder: Folder) -> Result<Request<Moved>> {
    Request::new(
        Method::POST,
        format!("{}/move", message_path(address, id)),
        json::<Moved>,
    )
    .json_body(&json!({ "folder": folder }))
}

pub(crate) fn messages_set_labels(
    address: &str,
    id: &str,
    changes: LabelChanges,
) -> Result<Request<Labels>> {
    Request::new(
        Method::POST,
        format!("{}/labels", message_path(address, id)),
        json::<Labels>,
    )
    .json_body(&changes)
}

pub(crate) fn threads_list(address: &str, page: Page) -> Result<Request<ThreadPage>> {
    Ok(Request::new(
        Method::GET,
        format!("{}/threads", mailbox_path(address)),
        json::<ThreadPage>,
    )
    .query("limit", number(page.limit))
    .query("cursor", page.cursor))
}

pub(crate) fn threads_get(address: &str, thread_id: &str) -> Result<Request<Thread>> {
    Ok(Request::new(
        Method::GET,
        format!("{}/threads/{}", mailbox_path(address), segment(thread_id)),
        json::<Thread>,
    ))
}

// Agent webhooks

pub(crate) fn agent_webhooks_create(webhook: CreateWebhook) -> Result<Request<CreatedWebhook>> {
    Request::new(
        Method::POST,
        "/agent-webhooks".into(),
        json::<CreatedWebhook>,
    )
    .json_body(&webhook)
}

pub(crate) fn agent_webhooks_list() -> Result<Request<Vec<Webhook>>> {
    Ok(Request::new(
        Method::GET,
        "/agent-webhooks".into(),
        data::<Vec<Webhook>>,
    ))
}

pub(crate) fn agent_webhooks_get(id: &str) -> Result<Request<Webhook>> {
    Ok(Request::new(
        Method::GET,
        format!("/agent-webhooks/{}", segment(id)),
        json::<Webhook>,
    ))
}

pub(crate) fn agent_webhooks_delete(id: &str) -> Result<Request<()>> {
    Ok(Request::new(
        Method::DELETE,
        format!("/agent-webhooks/{}", segment(id)),
        discard,
    ))
}

pub(crate) fn agent_webhooks_deliveries(
    id: &str,
    page: ListDeliveries,
) -> Result<Request<DeliveryPage>> {
    Ok(Request::new(
        Method::GET,
        format!("/agent-webhooks/{}/deliveries", segment(id)),
        json::<DeliveryPage>,
    )
    .query("limit", number(page.limit))
    .query("offset", number(page.offset)))
}

pub(crate) fn agent_webhooks_test(id: &str) -> Result<Request<Delivery>> {
    Ok(Request::new(
        Method::POST,
        format!("/agent-webhooks/{}/test", segment(id)),
        json::<Delivery>,
    ))
}

pub(crate) fn agent_webhooks_resend(id: &str, delivery_id: &str) -> Result<Request<Delivery>> {
    Ok(Request::new(
        Method::POST,
        format!(
            "/agent-webhooks/{}/deliveries/{}/resend",
            segment(id),
            segment(delivery_id)
        ),
        json::<Delivery>,
    ))
}

// Downloads

/// An attachment answers raw bytes, not JSON: the bytes, the `Content-Type` and the name from
/// `Content-Disposition`.
fn attachment(raw: &RawResponse) -> Result<AttachmentDownload> {
    let header = |name: &str| {
        raw.headers
            .get(name)
            .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
    };
    Ok(AttachmentDownload {
        content: raw.body.clone(),
        content_type: header("content-type"),
        filename: header("content-disposition").and_then(|disposition| filename_of(&disposition)),
    })
}

/// The name in a `Content-Disposition`: the percent-decoded `filename*=UTF-8''...` when there is one, else the
/// quoted `filename="..."`.
fn filename_of(disposition: &str) -> Option<String> {
    // ASCII lowercasing keeps every byte offset, so positions found in `lower` hold in `disposition`.
    let lower = disposition.to_ascii_lowercase();
    if let Some(start) = lower.find("filename*") {
        let rest = disposition[start + "filename*".len()..].trim_start();
        if let Some(rest) = rest.strip_prefix('=') {
            let rest = rest.trim_start();
            if rest
                .get(..7)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("utf-8''"))
            {
                let encoded = rest[7..].split(';').next().unwrap_or_default().trim();
                return Some(percent_decode(encoded));
            }
        }
    }
    for (start, _) in lower.match_indices("filename") {
        let preceded_by_name = disposition[..start]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric() || before == '_' || before == '*');
        if preceded_by_name {
            continue;
        }
        let rest = disposition[start + "filename".len()..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_owned());
        }
    }
    None
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |offset: usize| {
            bytes
                .get(index + offset)
                .and_then(|digit| (*digit as char).to_digit(16))
        };
        match (bytes[index], hex(1), hex(2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                index += 3;
            }
            (byte, _, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_prefers_the_encoded_name() {
        let disposition =
            r#"attachment; filename="r_sum_.bin"; filename*=UTF-8''r%C3%A9sum%C3%A9%20%281%29.bin"#;
        assert_eq!(filename_of(disposition).as_deref(), Some("résumé (1).bin"));
    }

    #[test]
    fn filename_falls_back_to_the_quoted_name() {
        assert_eq!(
            filename_of(r#"attachment; filename="a;b.txt""#).as_deref(),
            Some("a;b.txt")
        );
        assert_eq!(filename_of("attachment"), None);
        assert_eq!(filename_of(r#"attachment; xfilename="no""#), None);
    }
}
