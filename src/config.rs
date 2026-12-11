//! Client configuration: the API key, the base URL and the timeout.

use std::fmt;
use std::time::Duration;

use reqwest::header::HeaderValue;

use crate::error::{Error, Result};

/// The environment variable the client reads the API key from when none is passed.
pub const API_KEY_ENV: &str = "PRAWNWIRE_API_KEY";

/// The base URL of the production API.
pub const DEFAULT_BASE_URL: &str = "https://api.prawnwire.com/v1";

/// How long a whole request may take unless [`ClientOptions::timeout`] says otherwise.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// The `User-Agent` of every request.
pub(crate) const USER_AGENT: &str = concat!("prawnwire-rust/", env!("CARGO_PKG_VERSION"));

/// Options for a client, besides the API key.
///
/// ```
/// use std::time::Duration;
/// use prawnwire::ClientOptions;
///
/// let options = ClientOptions::new()
///     .base_url("https://api.prawnwire.dev/v1")
///     .timeout(Duration::from_secs(10));
/// ```
#[derive(Debug, Clone)]
pub struct ClientOptions {
    base_url: String,
    timeout: Duration,
}

impl ClientOptions {
    /// The defaults: the production API and a 30 second timeout.
    pub fn new() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Where the API lives, ending in `/v1`. Trailing slashes are removed. The development server is
    /// `https://api.prawnwire.dev/v1`.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// How long a whole request may take, from connecting to the last byte of the answer. A request that takes
    /// longer fails with the code `"timeout"`. [`Duration::ZERO`] turns the timeout off.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// The API key. It never shows up in `Debug` output.
#[derive(Clone)]
pub(crate) struct ApiKey(String);

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Config {
    api_key: ApiKey,
    pub(crate) base_url: String,
    /// `None` means no timeout.
    pub(crate) timeout: Option<Duration>,
}

impl Config {
    /// The key argument wins over the environment variable. The key is trimmed and must not be empty.
    pub(crate) fn resolve(api_key: Option<&str>, options: ClientOptions) -> Result<Self> {
        let key = match api_key {
            Some(key) => key.trim().to_owned(),
            None => std::env::var(API_KEY_ENV)
                .unwrap_or_default()
                .trim()
                .to_owned(),
        };
        if key.is_empty() {
            return Err(Error::missing_api_key());
        }
        let config = Self {
            api_key: ApiKey(key),
            base_url: options.base_url.trim_end_matches('/').to_owned(),
            timeout: (!options.timeout.is_zero()).then_some(options.timeout),
        };
        config.authorization()?;
        Ok(config)
    }

    /// The `Authorization` header value, marked sensitive so HTTP library logs hide it.
    pub(crate) fn authorization(&self) -> Result<HeaderValue> {
        let mut value =
            HeaderValue::from_str(&format!("Bearer {}", self.api_key.0)).map_err(|_| {
                Error::new(
                    0,
                    "invalid_api_key",
                    "The API key has characters that cannot be sent in an HTTP header.",
                )
            })?;
        value.set_sensitive(true);
        Ok(value)
    }
}
