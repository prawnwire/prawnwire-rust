//! The Templates and Newsletters operations. Each is a [`Request`] whose body and answer are JSON values.

use reqwest::Method;
use serde_json::Value;

use crate::error::Result;
use crate::generic::{self, Style};
use crate::request::{segment, Request};

pub(crate) fn templates_list(query: Value) -> Result<Request<Value>> {
    generic::read("/templates".into(), Style::Email, &query)
}

pub(crate) fn templates_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/templates".into(), Style::Email, body)
}

pub(crate) fn templates_validate(body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        "/templates/validate".into(),
        Style::Email,
        body,
    )
}

pub(crate) fn templates_stats(template_id_or_alias: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/templates/{}/stats", segment(template_id_or_alias)),
        Style::Email,
        &Value::Null,
    )
}

pub(crate) fn templates_get(template_id_or_alias: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/templates/{}", segment(template_id_or_alias)),
        Style::Email,
        &Value::Null,
    )
}

pub(crate) fn templates_edit(template_id_or_alias: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PUT,
        format!("/templates/{}", segment(template_id_or_alias)),
        Style::Email,
        body,
    )
}

pub(crate) fn templates_delete(template_id_or_alias: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/templates/{}", segment(template_id_or_alias)),
        Style::Email,
    )
}

pub(crate) fn suppressions_settings(stream: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/message-streams/{}/suppressions/settings", segment(stream)),
        Style::Email,
        &Value::Null,
    )
}

pub(crate) fn suppressions_update_settings(stream: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PUT,
        format!("/message-streams/{}/suppressions/settings", segment(stream)),
        Style::Email,
        body,
    )
}

pub(crate) fn contacts_batch(contacts: Vec<Value>) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        "/contacts/batch".into(),
        Style::Snake,
        generic::wrap("contacts", contacts),
    )
}

pub(crate) fn contacts_delete(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/contacts/delete".into(), Style::Snake, body)
}

pub(crate) fn contacts_suppression(query: Value) -> Result<Request<Value>> {
    generic::read("/contacts/suppression".into(), Style::Snake, &query)
}

pub(crate) fn contacts_suppression_remove(body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        "/contacts/suppression/remove".into(),
        Style::Snake,
        body,
    )
}

pub(crate) fn events_send(mut event: Value) -> Result<Request<Value>> {
    let key = generic::take_key(&mut event);
    let request = generic::write(Method::POST, "/events".into(), Style::Snake, event)?;
    Ok(match key {
        Some(key) => request.header("Idempotency-Key", key),
        None => request,
    })
}

pub(crate) fn events_batch(events: Vec<Value>) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        "/events/batch".into(),
        Style::Snake,
        generic::wrap("events", events),
    )
}

pub(crate) fn events_names() -> Result<Request<Value>> {
    generic::read("/events/names".into(), Style::Snake, &Value::Null)
}

pub(crate) fn events_declare(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/events/names".into(), Style::Snake, body)
}

pub(crate) fn lists_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/lists".into(), Style::Snake, body)
}

pub(crate) fn fields_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/fields".into(), Style::Snake, body)
}

pub(crate) fn fields_delete(key: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/fields/{}", segment(key)),
        Style::Snake,
    )
}

pub(crate) fn sending_addresses_list() -> Result<Request<Value>> {
    generic::read("/sending-addresses".into(), Style::Snake, &Value::Null)
}

pub(crate) fn campaigns_list(query: Value) -> Result<Request<Value>> {
    generic::read("/campaigns".into(), Style::Snake, &query)
}

pub(crate) fn campaigns_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/campaigns".into(), Style::Snake, body)
}

pub(crate) fn campaigns_get(campaign_id: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/campaigns/{}", segment(campaign_id)),
        Style::Snake,
        &Value::Null,
    )
}

pub(crate) fn campaigns_update(campaign_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/campaigns/{}", segment(campaign_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn campaigns_duplicate(campaign_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/campaigns/{}/duplicate", segment(campaign_id)),
        Style::Snake,
    )
}

pub(crate) fn campaigns_submit(campaign_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write_if(
        Method::POST,
        format!("/campaigns/{}/submit", segment(campaign_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn campaigns_schedule(campaign_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        format!("/campaigns/{}/schedule", segment(campaign_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn campaigns_pause(campaign_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/campaigns/{}/pause", segment(campaign_id)),
        Style::Snake,
    )
}

pub(crate) fn campaigns_resume(campaign_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/campaigns/{}/resume", segment(campaign_id)),
        Style::Snake,
    )
}

pub(crate) fn campaigns_cancel(campaign_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/campaigns/{}/cancel", segment(campaign_id)),
        Style::Snake,
    )
}

pub(crate) fn campaigns_report(campaign_id: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/campaigns/{}/report", segment(campaign_id)),
        Style::Snake,
        &Value::Null,
    )
}

pub(crate) fn flows_list(query: Value) -> Result<Request<Value>> {
    generic::read("/flows".into(), Style::Snake, &query)
}

pub(crate) fn flows_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/flows".into(), Style::Snake, body)
}

pub(crate) fn flows_get(flow_id: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/flows/{}", segment(flow_id)),
        Style::Snake,
        &Value::Null,
    )
}

pub(crate) fn flows_update(flow_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/flows/{}", segment(flow_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn flows_duplicate(flow_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/flows/{}/duplicate", segment(flow_id)),
        Style::Snake,
    )
}

pub(crate) fn flows_turn_on(flow_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/flows/{}/turn-on", segment(flow_id)),
        Style::Snake,
    )
}

pub(crate) fn flows_turn_off(flow_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/flows/{}/turn-off", segment(flow_id)),
        Style::Snake,
    )
}

pub(crate) fn flows_pause(flow_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/flows/{}/pause", segment(flow_id)),
        Style::Snake,
    )
}

pub(crate) fn flows_resume(flow_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/flows/{}/resume", segment(flow_id)),
        Style::Snake,
    )
}

pub(crate) fn flows_stop(flow_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/flows/{}/stop", segment(flow_id)),
        Style::Snake,
    )
}

pub(crate) fn flows_backfill(flow_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        format!("/flows/{}/backfill", segment(flow_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn flows_report(flow_id: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/flows/{}/report", segment(flow_id)),
        Style::Snake,
        &Value::Null,
    )
}

pub(crate) fn lists_get(list_id: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/lists/{}", segment(list_id)),
        Style::Snake,
        &Value::Null,
    )
}

pub(crate) fn lists_update(list_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/lists/{}", segment(list_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn lists_delete(list_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/lists/{}", segment(list_id)),
        Style::Snake,
    )
}

pub(crate) fn segments_list(query: Value) -> Result<Request<Value>> {
    generic::read("/segments".into(), Style::Snake, &query)
}

pub(crate) fn segments_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/segments".into(), Style::Snake, body)
}

pub(crate) fn segments_count(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/segments/count".into(), Style::Snake, body)
}

pub(crate) fn segments_update(segment_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/segments/{}", segment(segment_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn segments_delete(segment_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/segments/{}", segment(segment_id)),
        Style::Snake,
    )
}

pub(crate) fn forms_list() -> Result<Request<Value>> {
    generic::read("/forms".into(), Style::Snake, &Value::Null)
}

pub(crate) fn forms_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/forms".into(), Style::Snake, body)
}

pub(crate) fn forms_update(form_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/forms/{}", segment(form_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn forms_delete(form_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/forms/{}", segment(form_id)),
        Style::Snake,
    )
}

pub(crate) fn goals_list() -> Result<Request<Value>> {
    generic::read("/goals".into(), Style::Snake, &Value::Null)
}

pub(crate) fn goals_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/goals".into(), Style::Snake, body)
}

pub(crate) fn goals_update(goal_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/goals/{}", segment(goal_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn goals_delete(goal_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/goals/{}", segment(goal_id)),
        Style::Snake,
    )
}

pub(crate) fn folders_list(query: Value) -> Result<Request<Value>> {
    generic::read("/folders".into(), Style::Snake, &query)
}

pub(crate) fn folders_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/folders".into(), Style::Snake, body)
}

pub(crate) fn folders_rename(folder_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/folders/{}", segment(folder_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn folders_delete(folder_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/folders/{}", segment(folder_id)),
        Style::Snake,
    )
}

pub(crate) fn folders_move(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/folders/move".into(), Style::Snake, body)
}

pub(crate) fn campaigns_attach_goal(campaign_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        format!("/campaigns/{}/goal", segment(campaign_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn newsletters_render(body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        "/newsletters/render".into(),
        Style::Snake,
        body,
    )
}

pub(crate) fn newsletters_check(body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::POST,
        "/newsletters/check".into(),
        Style::Snake,
        body,
    )
}

pub(crate) fn newsletters_test(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/newsletters/test".into(), Style::Snake, body)
}

pub(crate) fn themes_list() -> Result<Request<Value>> {
    generic::read("/themes".into(), Style::Snake, &Value::Null)
}

pub(crate) fn themes_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/themes".into(), Style::Snake, body)
}

pub(crate) fn themes_update(theme_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/themes/{}", segment(theme_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn themes_delete(theme_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/themes/{}", segment(theme_id)),
        Style::Snake,
    )
}

pub(crate) fn themes_set_default(theme_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/themes/{}/default", segment(theme_id)),
        Style::Snake,
    )
}

pub(crate) fn components_list(query: Value) -> Result<Request<Value>> {
    generic::read("/components".into(), Style::Snake, &query)
}

pub(crate) fn components_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/components".into(), Style::Snake, body)
}

pub(crate) fn components_get(component_id: &str) -> Result<Request<Value>> {
    generic::read(
        format!("/components/{}", segment(component_id)),
        Style::Snake,
        &Value::Null,
    )
}

pub(crate) fn components_update(component_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/components/{}", segment(component_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn components_delete(component_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/components/{}", segment(component_id)),
        Style::Snake,
    )
}

pub(crate) fn footers_list() -> Result<Request<Value>> {
    generic::read("/footers".into(), Style::Snake, &Value::Null)
}

pub(crate) fn footers_create(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/footers".into(), Style::Snake, body)
}

pub(crate) fn footers_update(footer_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/footers/{}", segment(footer_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn footers_delete(footer_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/footers/{}", segment(footer_id)),
        Style::Snake,
    )
}

pub(crate) fn footers_set_default(footer_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::POST,
        format!("/footers/{}/default", segment(footer_id)),
        Style::Snake,
    )
}

pub(crate) fn lists_set_footer(list_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PUT,
        format!("/lists/{}/footer", segment(list_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn assets_list(query: Value) -> Result<Request<Value>> {
    generic::read("/assets".into(), Style::Snake, &query)
}

pub(crate) fn assets_upload(body: Value) -> Result<Request<Value>> {
    generic::write(Method::POST, "/assets".into(), Style::Snake, body)
}

pub(crate) fn assets_update(asset_id: &str, body: Value) -> Result<Request<Value>> {
    generic::write(
        Method::PATCH,
        format!("/assets/{}", segment(asset_id)),
        Style::Snake,
        body,
    )
}

pub(crate) fn assets_delete(asset_id: &str) -> Result<Request<Value>> {
    generic::bare(
        Method::DELETE,
        format!("/assets/{}", segment(asset_id)),
        Style::Snake,
    )
}
