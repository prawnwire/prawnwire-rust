//! The parts of a round trip that do not depend on sync or async I/O: what to send, and what an answer means.

use std::error::Error as StdError;
use std::time::{Duration, SystemTime};

use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::encode::percent_encode;
use crate::error::{Error, ErrorCode, Result};

/// One API call, described but not yet sent. `T` is what a successful answer turns into.
pub(crate) struct Request<T> {
    pub(crate) method: Method,
    pub(crate) path: String,
    pub(crate) query: Vec<(String, String)>,
    pub(crate) headers: Vec<(&'static str, String)>,
    pub(crate) body: Option<Vec<u8>>,
    pub(crate) accept: &'static str,
    parse: fn(&RawResponse) -> Result<T>,
}

/// An answer as it came off the wire.
pub(crate) struct RawResponse {
    pub(crate) status: u16,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Vec<u8>,
}

impl<T> Request<T> {
    pub(crate) fn new(method: Method, path: String, parse: fn(&RawResponse) -> Result<T>) -> Self {
        Self {
            method,
            path,
            query: Vec::new(),
            headers: Vec::new(),
            body: None,
            accept: "application/json",
            parse,
        }
    }

    /// Adds a query parameter. A value of `None` is left out.
    pub(crate) fn query(mut self, name: &'static str, value: Option<String>) -> Self {
        if let Some(value) = value {
            self.query.push((name.to_owned(), value));
        }
        self
    }

    /// Adds query parameters whose names are only known at run time.
    pub(crate) fn query_pairs(mut self, pairs: Vec<(String, String)>) -> Self {
        self.query.extend(pairs);
        self
    }

    /// Adds a request header.
    pub(crate) fn header(mut self, name: &'static str, value: String) -> Self {
        self.headers.push((name, value));
        self
    }

    /// Sets the body to the compact JSON of `body`.
    pub(crate) fn json_body(mut self, body: &impl Serialize) -> Result<Self> {
        self.body = Some(serde_json::to_vec(body).map_err(Error::invalid_request)?);
        Ok(self)
    }

    pub(crate) fn accept(mut self, accept: &'static str) -> Self {
        self.accept = accept;
        self
    }

    /// The URL: the base, the path and the encoded query.
    pub(crate) fn url(&self, base_url: &str) -> String {
        let mut url = format!("{base_url}{}", self.path);
        for (index, (name, value)) in self.query.iter().enumerate() {
            url.push(if index == 0 { '?' } else { '&' });
            url.push_str(&percent_encode(name));
            url.push('=');
            url.push_str(&percent_encode(value));
        }
        url
    }

    /// The result of an answer: what a 2xx turns into, else the error it is.
    pub(crate) fn finish(&self, raw: RawResponse) -> Result<T> {
        if !(200..300).contains(&raw.status) {
            return Err(response_error(&raw));
        }
        (self.parse)(&raw)
    }
}

/// A path segment, percent-encoded as one segment.
pub(crate) fn segment(text: &str) -> String {
    percent_encode(text)
}

/// Parses a 2xx body as JSON of type `T`.
pub(crate) fn json<T: DeserializeOwned>(raw: &RawResponse) -> Result<T> {
    let value: serde_json::Value = serde_json::from_slice(&raw.body).map_err(|cause| {
        Error::invalid_response(
            raw.status,
            "The API answered with a body that is not valid JSON.",
            cause,
        )
    })?;
    serde_json::from_value(value).map_err(|cause| {
        Error::invalid_response(
            raw.status,
            "The API answered with a body of an unexpected shape.",
            cause,
        )
    })
}

/// Parses a 2xx body of the form `{"data": ...}` and keeps what `data` holds.
pub(crate) fn data<T: DeserializeOwned>(raw: &RawResponse) -> Result<T> {
    #[derive(Deserialize)]
    struct Envelope<T> {
        data: T,
    }
    json::<Envelope<T>>(raw).map(|envelope| envelope.data)
}

/// Checks that a 2xx body is JSON and throws it away, for calls that return nothing.
pub(crate) fn discard(raw: &RawResponse) -> Result<()> {
    json::<serde_json::Value>(raw).map(drop)
}

/// The error for a non-2xx answer. It is chosen by the shape of the body, not by the route: `{ErrorCode, Message}`,
/// `{error: {code, message}}`, or neither.
fn response_error(raw: &RawResponse) -> Error {
    let mut code = ErrorCode::Text("http_error".to_owned());
    let mut message = format!("Request failed with status {}.", raw.status);
    if let Ok(serde_json::Value::Object(body)) =
        serde_json::from_slice::<serde_json::Value>(&raw.body)
    {
        if let Some(number) = body.get("ErrorCode").and_then(serde_json::Value::as_number) {
            let number = number
                .as_i64()
                .or_else(|| number.as_f64().map(|float| float as i64));
            if let Some(number) = number {
                code = ErrorCode::Number(number);
                if let Some(text) = body.get("Message").and_then(serde_json::Value::as_str) {
                    message = text.to_owned();
                }
            }
        } else if let Some(error) = body.get("error").and_then(serde_json::Value::as_object) {
            if let Some(text) = error.get("code").and_then(serde_json::Value::as_str) {
                code = ErrorCode::Text(text.to_owned());
            }
            if let Some(text) = error.get("message").and_then(serde_json::Value::as_str) {
                message = text.to_owned();
            }
        }
    }
    let retry_after = if raw.status == 429 {
        raw.headers
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| parse_retry_after(value, SystemTime::now()))
    } else {
        None
    };
    Error::from_api(raw.status, code, message, retry_after)
}

/// Whole seconds from a `Retry-After` header: a number, or an HTTP date (rounded up, never below zero).
/// Anything else is `None`.
fn parse_retry_after(header: &str, now: SystemTime) -> Option<u64> {
    let value = header.trim();
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Some(value.parse().unwrap_or(u64::MAX));
    }
    let date = httpdate::parse_http_date(value).ok()?;
    Some(match date.duration_since(now) {
        Ok(wait) => wait.as_secs() + u64::from(wait.subsec_nanos() > 0),
        Err(_) => 0,
    })
}

/// The error for a request that failed before an answer was read: a timeout or a network failure.
pub(crate) fn transport_error(error: reqwest::Error, timeout: Option<Duration>) -> Error {
    let error = error.without_url();
    if error.is_timeout() {
        let limit = timeout.map_or(0, |timeout| timeout.as_millis());
        return Error::new(
            0,
            "timeout",
            format!("The request timed out after {limit} ms."),
        )
        .with_source(error);
    }
    let mut message = String::from("Could not reach the Prawnwire API");
    let mut cause: Option<&(dyn StdError + 'static)> = error.source();
    while let Some(inner) = cause {
        message.push_str(": ");
        message.push_str(&inner.to_string());
        cause = inner.source();
    }
    Error::new(0, "network_error", message).with_source(error)
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;

    #[test]
    fn retry_after_reads_seconds_and_dates() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        assert_eq!(parse_retry_after("60", now), Some(60));
        assert_eq!(parse_retry_after(" 7 ", now), Some(7));
        assert_eq!(parse_retry_after("soon", now), None);
        assert_eq!(parse_retry_after("-5", now), None);
        assert_eq!(parse_retry_after("", now), None);
        // 2001-09-09T01:46:40Z is 1_000_000_000; the date below is 90.5 seconds later.
        let later = UNIX_EPOCH + Duration::from_millis(1_000_000_000_000 - 500);
        assert_eq!(
            parse_retry_after("Sun, 09 Sep 2001 01:48:10 GMT", later),
            Some(91)
        );
        assert_eq!(
            parse_retry_after("Sun, 09 Sep 2001 01:40:00 GMT", now),
            Some(0)
        );
    }
}
