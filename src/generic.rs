//! The Templates and Newsletters calls share one set of naming rules (see the conformance README, 2.1): request and answer
//! bodies are [`serde_json::Value`]s with snake_case keys, a lone `data` is unwrapped, and the Postmark style routes
//! (templates, template sends, suppression settings) are written in snake_case here and PascalCase on the wire.

use reqwest::Method;
use serde_json::{Map, Value};

use crate::error::Result;
use crate::request::{json, RawResponse, Request};

/// How the names of a route are written on the wire.
#[derive(Clone, Copy)]
pub(crate) enum Style {
    /// Every other route: `user_id`, `next_cursor`. The names are the same here and on the wire.
    Snake,
    /// Postmark style: `TemplateAlias`, `MessageID`.
    Email,
}

/// Values under these keys are user data or free form documents. Their own keys are never renamed.
const VERBATIM: [&str; 21] = [
    "fields",
    "metadata",
    "properties",
    "template_model",
    "test_render_model",
    "suggested_template_model",
    "blocks",
    "trigger",
    "config",
    "scope",
    "criteria",
    "rule",
    "style",
    "list_blocks",
    "all_blocks",
    "goal",
    "lanes",
    "steps",
    "lists",
    "event",
    "email",
];

/// Wire names that end in `Id` and stay that way.
const KEEP_ID: [&str; 2] = ["TemplateId", "AssociatedServerId"];

fn pascal(key: &str) -> String {
    let mut out: String = key
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect();
    if out.ends_with("Id") && !KEEP_ID.contains(&out.as_str()) {
        out.truncate(out.len() - 2);
        out.push_str("ID");
    }
    out
}

fn snake(key: &str) -> String {
    let key = key
        .strip_suffix("ID")
        .map_or_else(|| key.to_owned(), |rest| format!("{rest}Id"));
    let mut out = String::with_capacity(key.len() + 4);
    for (index, character) in key.chars().enumerate() {
        if character.is_uppercase() {
            if index > 0 {
                out.push('_');
            }
            out.extend(character.to_lowercase());
        } else {
            out.push(character);
        }
    }
    out
}

fn rename(value: Value, to_wire: bool) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| rename(item, to_wire))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| {
                    let verbatim = VERBATIM.contains(&snake(&key).as_str());
                    let name = if to_wire { pascal(&key) } else { snake(&key) };
                    (
                        name,
                        if verbatim {
                            item
                        } else {
                            rename(item, to_wire)
                        },
                    )
                })
                .collect(),
        ),
        other => other,
    }
}

fn to_wire(value: Value, style: Style) -> Value {
    match style {
        Style::Snake => value,
        Style::Email => rename(value, true),
    }
}

/// A body with `data` and nothing else is that `data`.
fn unwrap_data(value: Value) -> Value {
    match value {
        Value::Object(mut map) if map.len() == 1 && map.contains_key("data") => {
            map.remove("data").unwrap_or(Value::Null)
        }
        other => other,
    }
}

fn parse_snake(raw: &RawResponse) -> Result<Value> {
    json::<Value>(raw).map(unwrap_data)
}

fn parse_email(raw: &RawResponse) -> Result<Value> {
    json::<Value>(raw).map(|value| unwrap_data(rename(value, false)))
}

fn parser(style: Style) -> fn(&RawResponse) -> Result<Value> {
    match style {
        Style::Snake => parse_snake,
        Style::Email => parse_email,
    }
}

fn query_pairs(query: &Value, style: Style) -> Vec<(String, String)> {
    let Value::Object(map) = query else {
        return Vec::new();
    };
    map.iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| {
            let name = match style {
                Style::Snake => key.clone(),
                Style::Email => pascal(key),
            };
            let text = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            (name, text)
        })
        .collect()
}

/// A GET with the query parameters of `query` (`Value::Null` for none).
pub(crate) fn read(path: String, style: Style, query: &Value) -> Result<Request<Value>> {
    Ok(Request::new(Method::GET, path, parser(style)).query_pairs(query_pairs(query, style)))
}

/// A call without a body.
pub(crate) fn bare(method: Method, path: String, style: Style) -> Result<Request<Value>> {
    Ok(Request::new(method, path, parser(style)))
}

/// A call with a JSON body.
pub(crate) fn write(
    method: Method,
    path: String,
    style: Style,
    body: Value,
) -> Result<Request<Value>> {
    Request::new(method, path, parser(style)).json_body(&to_wire(body, style))
}

/// A call with a body when `body` is not `null`, and none when it is.
pub(crate) fn write_if(
    method: Method,
    path: String,
    style: Style,
    body: Value,
) -> Result<Request<Value>> {
    if body.is_null() {
        bare(method, path, style)
    } else {
        write(method, path, style, body)
    }
}

/// The `idempotency_key` of an event, which travels as a header and not in the body.
pub(crate) fn take_key(body: &mut Value) -> Option<String> {
    body.as_object_mut()?
        .remove("idempotency_key")
        .and_then(|key| key.as_str().map(str::to_owned))
}

/// `{ name: items }`.
pub(crate) fn wrap(name: &str, items: Vec<Value>) -> Value {
    let mut map = Map::new();
    map.insert(name.to_owned(), Value::Array(items));
    Value::Object(map)
}
