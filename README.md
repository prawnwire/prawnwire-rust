# prawnwire

The official Rust client for the [Prawnwire](https://prawnwire.com) email API. Async on `reqwest` with rustls,
typed requests and results, no `unsafe`, and a `blocking` feature for code without an async runtime.

```sh
cargo add prawnwire
# for a synchronous client too:
cargo add prawnwire --features blocking
```

## Send an email

Create an API key in the Prawnwire console with the `email:send` scope. Send from an address on one of your
verified domains.

```rust
use prawnwire::{Prawnwire, SendEmail};

#[tokio::main]
async fn main() -> Result<(), prawnwire::Error> {
    // Prawnwire::from_env() reads PRAWNWIRE_API_KEY. Or pass the key.
    let client = Prawnwire::new("pw_live_...")?;

    let sent = client
        .emails
        .send(
            SendEmail::new("Ada <ada@example.com>", "grace@example.org", "Welcome")
                .with_text("Hi Grace, welcome aboard.")
                .with_html("<p>Hi Grace, welcome aboard.</p>")
                .with_tag("welcome")
                .with_metadata([("plan", "pro")]),
        )
        .await?;

    println!("queued {} at {}", sent.message_id, sent.submitted_at);
    Ok(())
}
```

A message needs a sender, at least one recipient, and a text body, an HTML body or both. `to`, `cc`, `bcc` and
`reply_to` take one address or a list (`["grace@example.org", "linus@example.org"]`). A list is sent comma
separated, so put a display name that contains a comma in quotes: `"\"Doe, Jane\" <jane@example.org>"`. The other
setters are `with_header`, `with_headers`, `with_attachment` and `with_track_opens` (accepted and ignored until open
tracking ships). An `Attachment` takes bytes (`Attachment::from_bytes`) or base64 text (`Attachment::from_base64`).

Limits: 50 recipients across `to`, `cc` and `bcc`, 10 MiB per message including attachments.

## Send a batch

`emails.send_batch` sends up to 500 messages in one request and returns one outcome per message, in order. A message
the API refuses does not make the call fail; look at each outcome.

```rust
use prawnwire::{BatchResult, SendEmail};

let messages: Vec<SendEmail> = users
    .iter()
    .map(|user| SendEmail::new("Ada <ada@example.com>", user.email.as_str(), "Your weekly summary").with_text(summary_for(user)))
    .collect();

for (user, outcome) in users.iter().zip(client.emails.send_batch(messages).await?) {
    match outcome {
        BatchResult::Sent(sent) => println!("{} {}", user.email, sent.message_id),
        BatchResult::Refused(refusal) => eprintln!("{} {} {}", user.email, refusal.error_code, refusal.message),
    }
}
```

## Send with a template

Write a template once, then send it with the values for each message.

```rust
use prawnwire::{Prawnwire, SendTemplate};
use serde_json::json;

let client = Prawnwire::from_env()?;

client
    .templates
    .create(json!({
        "name": "Receipt",
        "alias": "receipt",
        "subject": "Receipt {{receipt_id}}",
        "html_body": "<p>Hi {{name}}, thanks for your order.</p>",
    }))
    .await?;

let sent = client
    .emails
    .send_with_template(SendTemplate::with_alias(
        "Northwind <billing@example.com>",
        "ada@example.com",
        "receipt", // or SendTemplate::with_id(.., 7, ..)
        json!({ "name": "Ada", "receipt_id": "R-7" }),
    ))
    .await?;
println!("queued {}", sent.message_id);
```

A `SendTemplate` takes the builders of `SendEmail` except the subject and the bodies. The keys of the model are yours and are never
renamed. A value the template writes outside any section is required: leave it out and the call fails with code `1120`.
`emails.send_batch_with_templates(messages)` sends up to 500 and returns one result per message, like `send_batch`.

`templates.list`, `get`, `edit`, `delete`, `stats` and `validate` manage templates and need the `templates` scope.

## Other calls

Every call is a method on a field of the client: `client.emails.send(...)`, `client.agent_mailboxes.messages.list(...)`.
All 46 operations of the API are covered.

| Call | Does | Key scope |
|---|---|---|
| `me()` | The organization and key you are authenticated as | none |
| `domains.list()` | The organization's domains | `domains:read` |
| `members.list()` | The organization's members | `members:read` |
| `plans.list()` | The public plans and Newsletters tiers | none |
| `emails.send(message)` | Send one message | `email:send` |
| `emails.send_batch(messages)` | Send up to 500 messages | `email:send` |
| `emails.list(ListEmails)` | Page of sent and queued messages: `EmailPage` | `email:read` |
| `emails.get(id)` | One message with bodies and delivery events | `email:read` |
| `suppressions.list(ListSuppressions)` | Addresses the organization will not send to | `email:read` |
| `suppressions.create(addresses)` | Suppress addresses by hand | `email:send` |
| `suppressions.delete(addresses)` | Reactivate addresses | `email:send` |
| `contacts.upsert(ContactUpsert)` | Create or update a Newsletters contact | `contacts:write` |
| `contacts.list(ListContacts)` | List contacts, or look one up by email | `contacts:read` |
| `contacts.recent(RecentContacts)` | The newest subscribers or the latest leavers | `contacts:read` |
| `contacts.get(id)` | One contact | `contacts:read` |
| `contacts.add_tag(email, tag)`, `contacts.remove_tag(email, tag)` | Tag a contact, or untag it | `contacts:write` |
| `lists.list()`, `fields.list()`, `tags.list()` | Contact lists, fields and tags | `contacts:read` |
| `hooks.create(event, url)`, `hooks.delete(id)` | Newsletters webhooks | `contacts:write` |

The Newsletters calls need an organization with Newsletters turned on. Outputs are plain structs with snake case
fields (`message_id`, `submitted_at`, `total_count`) that serialize as camelCase JSON.

## Events, audiences and campaigns

The rest of the Newsletters API has one resource each, on the async and the blocking client. They take and return
`serde_json::Value`s with snake_case keys, so a field the API adds later is there without a new release. Documents you write
(`blocks`, `steps`, `criteria`, `fields`, `properties`) keep their own names. A call returns the object the API sent, without its `data`
wrapper. Pass `Value::Null` where a call takes a query or a body and you have nothing to add.

| Resource | Calls |
|---|---|
| `events` | `send`, `batch`, `names`, `declare` |
| `contacts` | `batch`, `delete`, `suppression`, `suppression_remove`, `add_tag_for_user`, `remove_tag_for_user`; a contact is also found by `user_id` |
| `lists`, `fields` | `get`, `create`, `update`, `delete`, `set_footer`; `fields.create`, `fields.delete` |
| `segments`, `forms`, `goals` | `list`, `create`, `update`, `delete`; `segments.count` |
| `folders` | `list`, `create`, `rename`, `delete`, `move_to` |
| `campaigns` | `list`, `create`, `get`, `update`, `duplicate`, `submit`, `schedule`, `pause`, `resume`, `cancel`, `report`, `attach_goal` |
| `flows` | `list`, `create`, `get`, `update`, `duplicate`, `turn_on`, `turn_off`, `pause`, `resume`, `stop`, `backfill`, `report` |
| `newsletters` | `render`, `check`, `test` |
| `themes`, `footers`, `components`, `assets` | `list`, `create`, `update`, `delete`, plus `set_default`, `get` and `upload` where they apply |
| `sending_addresses` | `list` |
| `suppressions` | `settings`, `update_settings` |

```rust
use serde_json::json;

client
    .events
    .send(json!({ "name": "plan_upgraded", "user_id": "usr_42", "properties": { "plan": "pro" }, "idempotency_key": "evt-1" }))
    .await?;
```

## Agent mailboxes

Give an AI agent or a test runner a mailbox of its own on your verified domain. Create a key with the
`agent_mailboxes` scope in the Prawnwire console (it creates mailboxes and uses the ones it created;
`agent_mailboxes:all` uses every one in the organization). See the
[agent mailbox docs](https://docs.prawnwire.com/agents/overview/) for kept and throwaway mailboxes, limits and rules.

```rust
use prawnwire::{CreateMailbox, ListMessages, MailboxKind, OutgoingMessage};
use std::time::SystemTime;

// A throwaway mailbox for a sign-up test: it only receives, and deletes itself after an hour.
let started_at = SystemTime::now();
let mailbox = client
    .agent_mailboxes
    .create(CreateMailbox::new("walk-3", "example.com", "Sign-up walk 3", MailboxKind::Throwaway).with_expires_in(3600))
    .await?;

// ...trigger the email to mailbox.address, then read what arrived:
let page = client
    .agent_mailboxes
    .messages
    .list(&mailbox.address, ListMessages::new().with_since(started_at))
    .await?;
let mail = client.agent_mailboxes.messages.get(&mailbox.address, &page.messages[0].id).await?;
println!("{:?}", mail.links); // each link has a url and its text

// A kept mailbox can send and answer in a thread:
client
    .agent_mailboxes
    .messages
    .send(
        "support-agent@example.com",
        OutgoingMessage::reply(&mail.id).with_text("Thanks, we are looking into it."),
    )
    .await?;
```

`create` answers HTTP 201 for a mailbox that is ready and 202 for one that is still being created. Both succeed;
check `mailbox.status` and poll `agent_mailboxes.get` until it is `MailboxStatus::Ready`.

| Call | Does | Endpoint |
|---|---|---|
| `agent_mailboxes.create(CreateMailbox)` | Create a kept or throwaway mailbox, with a mailbox key if asked | `POST /agent-mailboxes` |
| `agent_mailboxes.list(Page)` | The mailboxes the key may use: `MailboxPage` | `GET /agent-mailboxes` |
| `agent_mailboxes.get(address)` | One mailbox | `GET /agent-mailboxes/{address}` |
| `agent_mailboxes.update(address, MailboxChanges)` | Rename, or move a throwaway mailbox's expiry | `PATCH /agent-mailboxes/{address}` |
| `agent_mailboxes.delete(address)` | Queue the deletion; its keys stop at once | `DELETE /agent-mailboxes/{address}` |
| `agent_mailboxes.create_key(address, KeyOptions)` | A `pwmk_` key for hosted MCP and the `prawnwire` command | `POST /agent-mailboxes/{address}/keys` |
| `agent_mailboxes.get_policy(address)` | Caps, pause switch, allow and block lists | `GET /agent-mailboxes/{address}/policy` |
| `agent_mailboxes.update_policy(address, PolicyChanges)` | Change the caps, loop guard setting or pause switch | `PATCH /agent-mailboxes/{address}/policy` |
| `agent_mailboxes.replace_rules(address, RulesUpdate)` | Replace the allow and block lists you pass | `PUT /agent-mailboxes/{address}/rules` |
| `agent_mailboxes.messages.list(address, ListMessages)` | Inbox and Junk, newest arrival first: `MessagePage` | `GET /agent-mailboxes/{address}/messages` |
| `agent_mailboxes.messages.get(address, id)` | One message with `text`, `html`, `links` and `attachments` | `GET /agent-mailboxes/{address}/messages/{id}` |
| `agent_mailboxes.messages.send(address, OutgoingMessage)` | Send, or reply with `OutgoingMessage::reply(id)` | `POST /agent-mailboxes/{address}/messages` |
| `agent_mailboxes.messages.download_attachment(address, id, attachment_id)` | `AttachmentDownload { content, content_type, filename }` | `GET /agent-mailboxes/{address}/messages/{id}/attachments/{attachmentId}` |
| `agent_mailboxes.messages.move_to(address, id, Folder)` | Move to a folder; the answer has the new id | `POST /agent-mailboxes/{address}/messages/{id}/move` |
| `agent_mailboxes.messages.set_labels(address, id, LabelChanges)` | Add and remove labels | `POST /agent-mailboxes/{address}/messages/{id}/labels` |
| `agent_mailboxes.threads.list(address, Page)` | Conversations, newest activity first | `GET /agent-mailboxes/{address}/threads` |
| `agent_mailboxes.threads.get(address, thread_id)` | One conversation with its messages | `GET /agent-mailboxes/{address}/threads/{threadId}` |
| `agent_webhooks.create(CreateWebhook)` | Add an endpoint; the `secret` is in this answer only | `POST /agent-webhooks` |
| `agent_webhooks.list()` | Endpoints this key may see | `GET /agent-webhooks` |
| `agent_webhooks.get(id)` | One endpoint | `GET /agent-webhooks/{id}` |
| `agent_webhooks.delete(id)` | Delete an endpoint with its log | `DELETE /agent-webhooks/{id}` |
| `agent_webhooks.deliveries(id, ListDeliveries)` | The delivery log: `DeliveryPage` | `GET /agent-webhooks/{id}/deliveries` |
| `agent_webhooks.test(id)` | Queue a `webhook.test` delivery | `POST /agent-webhooks/{id}/test` |
| `agent_webhooks.resend(id, delivery_id)` | Deliver an event again | `POST /agent-webhooks/{id}/deliveries/{deliveryId}/resend` |

Refusals are `prawnwire::Error`s whose `code` is the API's string code: `daily_cap`, `thread_cap`, `allowance`,
`paused`, `receive_only`, `loop_guard`, `recipient_blocked`, `recipient_not_allowed`, `quota_throwaways`,
`mailbox_not_ready`, `not_found` and the rest listed in the docs.

## Errors

Every failure is one `prawnwire::Error`:

```rust
use prawnwire::ErrorCode;

match client.emails.send(message).await {
    Ok(sent) => println!("queued {}", sent.message_id),
    Err(error) if error.status == 429 => {
        // The client never retries. Waiting is up to you.
        tokio::time::sleep(std::time::Duration::from_secs(error.retry_after.unwrap_or(60))).await;
    }
    Err(error) if error.code == ErrorCode::Number(406) => println!("every recipient is suppressed"),
    Err(error) if error.code == "daily_cap" => println!("try again tomorrow"),
    Err(error) => eprintln!("{} {}: {}", error.status, error.code, error.message),
}
```

| Field | Meaning |
|---|---|
| `status` | HTTP status. `0` when there was no response. |
| `code` | An `ErrorCode`: the API's string code (`"unauthorized"`, `"insufficient_scope"`), the integer `ErrorCode` of the email routes (`10` invalid key, `300` invalid message, `400` From domain not verified, `405` daily limit, `406` all recipients suppressed, `701` message not found), or a client code. |
| `message` | A human readable message. |
| `retry_after` | Seconds to wait, from `Retry-After` on a 429. |

The email routes answer `{"ErrorCode": 300, "Message": "..."}` and the others `{"error": {"code": "not_found",
"message": "..."}}`. The client reads the shape of the body, not the route, so a route that mixes both works too.
A body that is neither, such as the `413` for an oversized request, or an HTML page from a proxy, gives code
`http_error` and keeps the HTTP status.

Client codes: `missing_api_key` (no key passed and `PRAWNWIRE_API_KEY` unset), `network_error`, `timeout` (default
30 seconds), `invalid_response` and `http_error`. `std::error::Error::source()` holds the underlying error of a
`network_error` or a `timeout`. The client does not retry on its own, and it never sleeps because of `retry_after`.
A send has no idempotency key, so a retry after a timeout can deliver the mail twice.

## Webhooks

Prawnwire signs every delivery with the `Prawnwire-Signature` header. Check it against the body exactly as received,
before any JSON parsing, with the secret you got when you created the endpoint or hook:

```rust
use prawnwire::webhooks::verify_signature;

// In your handler: `body` is the raw request body (text or bytes) and `header` is the Prawnwire-Signature header.
if !verify_signature(body, header, "whsec_...") {
    return Err(StatusCode::BAD_REQUEST);
}
```

It returns `true` only for a genuine signature no more than 300 seconds old. `verify_signature_with` takes a
`VerifyOptions` for another tolerance or a fixed clock in tests. The comparison runs in constant time, a malformed
header returns `false`, and nothing is sent over the network.

## Optional values

Where the API tells a missing property from a `null` one, so does this crate. A request property you do not set is
left out of the body. One you clear is sent as `null`: `ContactUpsert::clear_name()` and `FieldValue::Null`. A
response property the API leaves out is `None`, and `CreatedMailbox::mailbox_key` is an `Option<Option<MailboxKey>>`
because the API leaves it out when no key was asked for and sends `null` when one could not be made. Unknown response
properties are ignored, and an enumeration value this version does not know is kept as `Other(text)`, so a value the
API adds later does not break an older client.

## Test keys

A key that starts with `pw_test_` runs every check a live key does and answers like a real send, with a
`message_id`, but queues nothing and counts toward no limit. Use it in CI and local development. Test-key message ids
do not exist in activity, so `emails.get` on one answers code `701`.

## Options

```rust
use std::time::Duration;
use prawnwire::{ClientOptions, Prawnwire};

let client = Prawnwire::with_options(
    Some("pw_live_..."), // None reads PRAWNWIRE_API_KEY
    ClientOptions::new()
        .base_url("https://api.prawnwire.com/v1") // the default
        .timeout(Duration::from_secs(30)),        // the default; Duration::ZERO turns it off
)?;
```

The client is cheap to clone and safe to share between tasks and threads. Its `Debug` output never shows the API key,
and neither does an error.

## Blocking client

With the `blocking` feature, `prawnwire::blocking::Prawnwire` has the same methods without `.await`:

```rust
let client = prawnwire::blocking::Prawnwire::new("pw_live_...")?;
let sent = client.emails.send(SendEmail::new("ada@example.com", "grace@example.org", "Hi").with_text("Hello"))?;
```

Do not use it inside async code: like every blocking HTTP client it runs a runtime of its own and panics if it is
created or dropped inside one.

## The API

Prawnwire's send API is Postmark-compatible: same paths under `https://api.prawnwire.com/v1`, same field names, same
error codes. See the [Postmark Email API](https://postmarkapp.com/developer/api/email-api) for the wire format. This
crate maps it to Rust names, and Postmark's own libraries also work against Prawnwire by changing the base URL and
token.

## License

MIT
