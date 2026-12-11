//! The conformance mock server (section 3 of the conformance README): a real HTTP server on 127.0.0.1, written on
//! `std::net` only, plus the helpers the tests share.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use regex::Regex;
use serde_json::Value;

/// How long a test waits for something that must happen, so a bug fails the test instead of hanging it.
const PATIENCE: Duration = Duration::from_secs(20);

/// `cases.json`, loaded once.
pub fn cases_file() -> Value {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cases.json"))
        .expect("cases.json");
    serde_json::from_str(&text).expect("cases.json is JSON")
}

/// Deep equality where `true` is not `1` and a string is not a number. Numbers compare by value, key order is
/// ignored, and both objects must have the same keys.
pub fn same(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && b.iter()
                    .all(|(key, value)| a.get(key).is_some_and(|other| same(other, value)))
        }
        _ => actual == expected,
    }
}

#[derive(Default)]
struct State {
    armed: Option<(Option<Value>, Option<Value>)>,
    count: usize,
    mismatches: Vec<String>,
    released: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("mock state")
    }
}

/// One case at a time: arm it, let the SDK call it, then read how many requests it saw and why any failed.
pub struct Mock {
    port: u16,
    shared: Arc<Shared>,
}

impl Mock {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("address").port();
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
        });
        let accepting = Arc::clone(&shared);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&accepting);
                thread::spawn(move || serve(stream, &shared));
            }
        });
        Self { port, shared }
    }

    /// The base URL the SDK is given, with its `/v1`.
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    pub fn arm(&self, request: Option<Value>, response: Option<Value>) {
        let mut state = self.shared.lock();
        state.armed = Some((request, response));
        state.count = 0;
        state.mismatches.clear();
        state.released = false;
    }

    /// Ends the case: waits until the server has seen `expected_count` requests (the SDK may give up on a hanging
    /// one before the server has read it), frees any held connection, and returns the request count and the
    /// mismatches.
    pub fn finish(&self, expected_count: usize) -> (usize, Vec<String>) {
        let mut state = self.shared.lock();
        while state.count < expected_count {
            let (next, waited) = self
                .shared
                .changed
                .wait_timeout(state, PATIENCE)
                .expect("mock state");
            state = next;
            if waited.timed_out() {
                break;
            }
        }
        state.released = true;
        self.shared.changed.notify_all();
        (state.count, state.mismatches.clone())
    }
}

struct Received {
    method: String,
    target: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<Received> {
    let mut data = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(position) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        data.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split(' ');
    let method = request_line.next()?.to_owned();
    let target = request_line.next()?.to_owned();
    let mut headers = HashMap::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let (name, value) = line.split_once(':')?;
        headers
            .entry(name.trim().to_ascii_lowercase())
            .or_insert_with(|| value.trim().to_owned());
    }
    let length: usize = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = data[head_end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(length);
    Some(Received {
        method,
        target,
        headers,
        body,
    })
}

fn serve(mut stream: TcpStream, shared: &Shared) {
    let Some(received) = read_request(&mut stream) else {
        return;
    };
    let armed = {
        let mut state = shared.lock();
        state.count += 1;
        shared.changed.notify_all();
        state.armed.clone()
    };
    let reason = match &armed {
        None => Some("no case is armed".to_owned()),
        Some((None, _)) => Some("this case expects no request".to_owned()),
        Some((Some(expected), _)) => mismatch_reason(expected, &received),
    };
    if let Some(reason) = reason {
        shared.lock().mismatches.push(reason.clone());
        let body = serde_json::json!({ "mismatch": reason }).to_string();
        respond(&mut stream, 599, &HashMap::new(), body.as_bytes());
        return;
    }
    let Some((_, Some(response))) = armed else {
        return;
    };
    match response.get("behavior").and_then(Value::as_str) {
        Some("hang") => {
            let mut state = shared.lock();
            while !state.released {
                let (next, waited) = shared
                    .changed
                    .wait_timeout(state, PATIENCE)
                    .expect("mock state");
                state = next;
                if waited.timed_out() {
                    break;
                }
            }
        }
        Some("closeConnection") => {}
        _ => {
            let payload = if let Some(body) = response.get("body") {
                serde_json::to_vec(body).expect("body")
            } else if let Some(text) = response.get("bodyText").and_then(Value::as_str) {
                text.as_bytes().to_vec()
            } else {
                let encoded = response
                    .get("bodyBase64")
                    .and_then(Value::as_str)
                    .expect("bodyBase64");
                STANDARD.decode(encoded).expect("base64")
            };
            let headers = response
                .get("headers")
                .and_then(Value::as_object)
                .map(|headers| {
                    headers
                        .iter()
                        .map(|(name, value)| {
                            (name.clone(), value.as_str().unwrap_or_default().to_owned())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let status = response
                .get("status")
                .and_then(Value::as_u64)
                .expect("status") as u16;
            respond(&mut stream, status, &headers, &payload);
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}

fn respond(stream: &mut TcpStream, status: u16, headers: &HashMap<String, String>, payload: &[u8]) {
    let mut head = format!("HTTP/1.1 {status} Mock\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!(
        "content-length: {}\r\nconnection: close\r\n\r\n",
        payload.len()
    ));
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(payload);
    let _ = stream.flush();
}

fn percent_decode(text: &str) -> String {
    let bytes = text.replace('+', " ").into_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let digit = |offset: usize| {
            bytes
                .get(index + offset)
                .and_then(|byte| (*byte as char).to_digit(16))
        };
        match (bytes[index], digit(1), digit(2)) {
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

/// Why the request the server saw differs from `case.request`, or `None` when it matches.
fn mismatch_reason(expected: &Value, received: &Received) -> Option<String> {
    let method = expected["method"].as_str().unwrap_or_default();
    if received.method != method {
        return Some(format!("method {} != {method}", received.method));
    }
    let (raw_path, raw_query) = received
        .target
        .split_once('?')
        .unwrap_or((received.target.as_str(), ""));
    let path = expected["path"].as_str().unwrap_or_default();
    if raw_path != format!("/v1{path}") {
        return Some(format!("path {raw_path} != /v1{path}"));
    }

    let mut query: HashMap<String, String> = HashMap::new();
    for pair in raw_query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if query
            .insert(percent_decode(name), percent_decode(value))
            .is_some()
        {
            return Some(format!("duplicate query parameters in {raw_query}"));
        }
    }
    let wanted = expected["query"].as_object().cloned().unwrap_or_default();
    let matches = expected
        .get("queryMatches")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut names: Vec<&String> = query.keys().collect();
    names.sort();
    let mut allowed: Vec<&String> = wanted.keys().chain(matches.keys()).collect();
    allowed.sort();
    if names != allowed {
        return Some(format!("query keys {names:?} != {allowed:?}"));
    }
    for (name, value) in &wanted {
        if Some(&query[name]) != value.as_str().map(str::to_owned).as_ref() {
            return Some(format!("query {name}={:?} != {value}", query[name]));
        }
    }
    for (name, pattern) in &matches {
        let regex = Regex::new(pattern.as_str().unwrap_or_default()).expect("queryMatches pattern");
        if !regex.is_match(&query[name]) {
            return Some(format!(
                "query {name}={:?} does not match {pattern}",
                query[name]
            ));
        }
    }

    if let Some(headers) = expected.get("headers").and_then(Value::as_object) {
        for (name, value) in headers {
            let name = name.to_ascii_lowercase();
            let mut seen = received.headers.get(&name).cloned();
            if name == "content-type" {
                seen =
                    seen.map(|seen| seen.split(';').next().unwrap_or_default().trim().to_owned());
            }
            if seen.as_deref() != value.as_str() {
                return Some(format!("header {name}={seen:?} != {value}"));
            }
        }
    }
    if let Some(headers) = expected.get("headersMatch").and_then(Value::as_object) {
        for (name, pattern) in headers {
            let regex =
                Regex::new(pattern.as_str().unwrap_or_default()).expect("headersMatch pattern");
            let seen = received.headers.get(&name.to_ascii_lowercase());
            if !seen.is_some_and(|seen| regex.is_match(seen)) {
                return Some(format!("header {name}={seen:?} does not match {pattern}"));
            }
        }
    }

    match expected.get("body") {
        Some(body) => match serde_json::from_slice::<Value>(&received.body) {
            Ok(parsed) if same(&parsed, body) => {}
            Ok(parsed) => return Some(format!("body {parsed} != {body}")),
            Err(_) => {
                return Some(format!(
                    "body is not JSON: {:?}",
                    String::from_utf8_lossy(&received.body)
                ))
            }
        },
        None => {
            if !received.body.is_empty() {
                return Some(format!(
                    "unexpected body {:?}",
                    String::from_utf8_lossy(&received.body)
                ));
            }
            if received.headers.contains_key("content-type") {
                return Some("a request without a body sent a content-type".to_owned());
            }
        }
    }
    None
}
