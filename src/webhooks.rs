//! Verifying the signature of a webhook Prawnwire sends to your endpoint.
//!
//! Every delivery carries a `Prawnwire-Signature` header: `t=<unix seconds>,v1=<lowercase hex>`. The signature
//! is the HMAC SHA-256 of `<t>.<body>`, keyed with the whole endpoint secret including its `whsec_` prefix.
//! Check it against the body exactly as received, before any JSON parsing.
//!
//! ```
//! use prawnwire::webhooks::verify_signature;
//!
//! # let (body, header, secret) = ("{}", "t=1,v1=00", "whsec_example");
//! if !verify_signature(body, header, secret) {
//!     // Answer 400 and drop the delivery.
//! }
//! ```

use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// How far the signed time may be from now, in seconds, unless you say otherwise.
pub const DEFAULT_TOLERANCE_SECONDS: u64 = 300;

/// Options for [`verify_signature_with`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyOptions {
    tolerance_seconds: u64,
    now: Option<i64>,
}

impl VerifyOptions {
    /// A tolerance of 300 seconds, judged against the clock.
    pub fn new() -> Self {
        Self {
            tolerance_seconds: DEFAULT_TOLERANCE_SECONDS,
            now: None,
        }
    }

    /// How far the signed time may be from now, either way. A signature exactly this old is still accepted.
    pub fn tolerance_seconds(mut self, seconds: u64) -> Self {
        self.tolerance_seconds = seconds;
        self
    }

    /// The current Unix time in seconds. Defaults to the clock; set it in tests.
    pub fn now(mut self, unix_seconds: i64) -> Self {
        self.now = Some(unix_seconds);
        self
    }
}

impl Default for VerifyOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Checks the `Prawnwire-Signature` header of a delivery with the default tolerance of 300 seconds.
///
/// `payload` is the request body exactly as received, as text or bytes. `secret` is the endpoint secret,
/// `whsec_...`, as returned when the endpoint or hook was created. Returns `true` only for a genuine, fresh
/// signature. A malformed header, a wrong signature and an expired one all return `false`; nothing panics and
/// nothing goes over the network.
pub fn verify_signature(payload: impl AsRef<[u8]>, header: &str, secret: &str) -> bool {
    verify_signature_with(payload, header, secret, &VerifyOptions::new())
}

/// Like [`verify_signature`], with a tolerance and a clock of your choosing.
pub fn verify_signature_with(
    payload: impl AsRef<[u8]>,
    header: &str,
    secret: &str,
    options: &VerifyOptions,
) -> bool {
    let (mut timestamp, mut signature) = (None, None);
    for part in header.split(',') {
        if let Some((name, value)) = part.split_once('=') {
            match name.trim() {
                "t" if timestamp.is_none() => timestamp = Some(value.trim()),
                "v1" if signature.is_none() => signature = Some(value.trim()),
                _ => {}
            }
        }
    }
    let (Some(timestamp), Some(signature)) = (timestamp, signature) else {
        return false;
    };
    if timestamp.is_empty() || !timestamp.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let (Ok(signed_at), Some(signature)) = (timestamp.parse::<i64>(), decode_hex(signature)) else {
        return false;
    };
    let now = options.now.unwrap_or_else(unix_now);
    if now.abs_diff(signed_at) > options.tolerance_seconds {
        return false;
    }
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(payload.as_ref());
    // `verify_slice` compares in constant time, and a signature of the wrong length is a mismatch.
    mac.verify_slice(&signature).is_ok()
}

fn unix_now() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

/// The bytes of a hex string of either case. `None` for an odd length, an empty string or a character that is
/// not a hex digit.
fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() & 1 == 1 {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16)?;
            let low = (pair[1] as char).to_digit(16)?;
            Some((high * 16 + low) as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_decoding_is_strict() {
        assert_eq!(decode_hex("00ff"), Some(vec![0, 255]));
        assert_eq!(decode_hex("00FF"), Some(vec![0, 255]));
        assert_eq!(decode_hex(""), None);
        assert_eq!(decode_hex("abc"), None);
        assert_eq!(decode_hex("zz"), None);
        assert_eq!(decode_hex("é1"), None);
    }
}
