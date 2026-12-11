//! Properties of the client that do not need a server.

use prawnwire::{
    ClientOptions, CreatedMailbox, CreatedWebhook, ErrorCode, Hook, MailboxKey, Prawnwire,
    SendEmail, SendResult,
};
use serde_json::json;

const KEY: &str = "pw_live_abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ";

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn clients_and_errors_can_be_shared_between_threads() {
    assert_send_sync::<Prawnwire>();
    assert_send_sync::<prawnwire::Error>();
    assert_send_sync::<SendEmail>();
}

#[test]
fn the_api_key_never_appears_in_debug_output() {
    let client = Prawnwire::with_options(Some(KEY), ClientOptions::new()).expect("client");
    for shown in [
        format!("{client:?}"),
        format!("{client:#?}"),
        format!("{:?}", client.emails),
    ] {
        assert!(!shown.contains(KEY), "{shown}");
        assert!(!shown.contains("pw_live_"), "{shown}");
    }
}

#[test]
fn a_blank_key_is_refused_before_any_request() {
    let error = Prawnwire::new("   ").expect_err("a blank key");
    assert_eq!(error.status, 0);
    assert_eq!(error.code, "missing_api_key");
    assert_eq!(error.retry_after, None);
    assert!(!error.message.contains(KEY));
}

#[test]
fn a_key_that_cannot_be_a_header_is_refused_without_echoing_it() {
    let error = Prawnwire::new("pw_live_\nbad").expect_err("a key with a newline");
    assert_eq!(error.status, 0);
    assert_eq!(error.code, "invalid_api_key");
    assert!(!error.message.contains("bad"));
}

#[test]
fn error_codes_tell_numbers_from_text() {
    assert_eq!(ErrorCode::Number(701), 701);
    assert_eq!(ErrorCode::Text("not_found".into()), "not_found");
    assert_ne!(ErrorCode::Text("10".into()), 10);
    assert_eq!(ErrorCode::Number(10).to_string(), "10");
}

#[test]
fn secrets_are_hidden_in_debug_output() {
    let hook: Hook = serde_json::from_value(json!({
        "id": "5f0e2a52", "event": "subscribed", "target_url": "https://example.com/hook",
        "created_at": "2026-11-20T10:00:00.000Z", "secret": "whsec_SECRET_ONE"
    }))
    .expect("hook");
    let webhook: CreatedWebhook = serde_json::from_value(json!({
        "id": "5f0e2a52", "url": "https://example.com/hook", "description": null, "events": ["agent.message.received"],
        "mailboxes": "own", "enabled": true, "disabled_reason": null, "secret_hint": "x9Qa",
        "created_at": "2026-12-10T09:30:00.000Z", "secret": "whsec_SECRET_TWO"
    }))
    .expect("webhook");
    let key: MailboxKey = serde_json::from_value(json!({
        "id": "pwk_1", "key": "pwmk_SECRET_THREE", "access": "read", "expires_at": "2026-12-11T09:30:00.000Z"
    }))
    .expect("key");
    let shown = format!("{hook:?} {webhook:?} {key:?}");
    assert!(!shown.contains("SECRET"), "{shown}");
}

#[test]
fn an_absent_a_null_and_a_present_mailbox_key_are_three_states() {
    let mailbox = json!({
        "address": "walk-3@example.com", "name": "Walk", "kind": "throwaway", "status": "ready", "paused": false,
        "expires_at": null, "created_at": "2026-12-10T09:30:00.000Z"
    });
    let with = |key: Option<serde_json::Value>| {
        let mut body = mailbox.clone();
        if let Some(key) = key {
            body["mailbox_key"] = key;
        }
        serde_json::from_value::<CreatedMailbox>(body).expect("created mailbox")
    };
    assert_eq!(with(None).mailbox_key, None);
    assert_eq!(with(Some(json!(null))).mailbox_key, Some(None));
    let key = json!({"id": "pwk_1", "key": "pwmk_x", "access": "act", "expires_at": "2026-12-11T09:30:00.000Z"});
    assert!(matches!(with(Some(key)).mailbox_key, Some(Some(_))));
}

#[test]
fn unknown_response_fields_and_enum_values_are_accepted() {
    let result: SendResult = serde_json::from_value(json!({
        "To": "grace@example.org", "SubmittedAt": "2026-12-10T09:30:00.123Z", "MessageID": "9d1f",
        "ErrorCode": 0, "Message": "OK", "SomethingNew": {"nested": true}
    }))
    .expect("a send result with an extra field");
    assert_eq!(result.message_id, "9d1f");
    let key: MailboxKey = serde_json::from_value(json!({
        "id": "pwk_1", "key": "k", "access": "superuser", "expires_at": "x"
    }))
    .expect("an access level from the future");
    assert_eq!(key.access.as_str(), "superuser");
}
