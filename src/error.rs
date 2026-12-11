//! The one error type of the client.

use std::error::Error as StdError;
use std::fmt;

/// The result of every client call.
pub type Result<T> = std::result::Result<T, Error>;

/// The code of an [`Error`].
///
/// The email routes of the API answer with an integer (`300`, `406`, `701`...). Every other route answers with
/// a string (`"not_found"`, `"daily_cap"`...). The client's own codes are strings too: `"missing_api_key"`,
/// `"network_error"`, `"timeout"`, `"invalid_response"` and `"http_error"` (an answer that is not the API's
/// JSON).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// The integer `ErrorCode` of the email style routes. It is not the HTTP status.
    Number(i64),
    /// The string code of the other routes, or one of the client's own codes.
    Text(String),
}

impl ErrorCode {
    /// The code as text, when it is a string code.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Number(_) => None,
        }
    }

    /// The code as a number, when it is the integer `ErrorCode` of an email route.
    pub fn as_number(&self) -> Option<i64> {
        match self {
            Self::Number(number) => Some(*number),
            Self::Text(_) => None,
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => number.fmt(f),
            Self::Text(text) => f.write_str(text),
        }
    }
}

impl PartialEq<&str> for ErrorCode {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == Some(*other)
    }
}

impl PartialEq<i64> for ErrorCode {
    fn eq(&self, other: &i64) -> bool {
        self.as_number() == Some(*other)
    }
}

/// Every failure of the client: an API refusal, a network failure, a timeout or an answer the client cannot read.
///
/// ```no_run
/// # async fn run(client: prawnwire::Prawnwire, message: prawnwire::SendEmail) {
/// match client.emails.send(message).await {
///     Ok(sent) => println!("queued {}", sent.message_id),
///     Err(error) if error.status == 429 => {
///         // The client never retries; waiting is up to you.
///         println!("slow down for {} seconds", error.retry_after.unwrap_or(60));
///     }
///     Err(error) => eprintln!("{} {}: {}", error.status, error.code, error.message),
/// }
/// # }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub struct Error {
    /// The HTTP status, or `0` when no HTTP response arrived or the request was never sent.
    pub status: u16,
    /// The API's code, or one of the client's own codes.
    pub code: ErrorCode,
    /// A human readable message.
    pub message: String,
    /// Seconds to wait, from the `Retry-After` header of an HTTP 429. `None` otherwise.
    pub retry_after: Option<u64>,
    source: Option<Box<dyn StdError + Send + Sync>>,
}

impl Error {
    pub(crate) fn new(status: u16, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            status,
            code: ErrorCode::Text(code.into()),
            message: message.into(),
            retry_after: None,
            source: None,
        }
    }

    pub(crate) fn from_api(
        status: u16,
        code: ErrorCode,
        message: String,
        retry_after: Option<u64>,
    ) -> Self {
        Self {
            status,
            code,
            message,
            retry_after,
            source: None,
        }
    }

    pub(crate) fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    pub(crate) fn missing_api_key() -> Self {
        Self::new(
            0,
            "missing_api_key",
            "No API key. Pass one to Prawnwire::new(api_key) or set the PRAWNWIRE_API_KEY environment variable.",
        )
    }

    pub(crate) fn invalid_response(status: u16, message: &str, cause: serde_json::Error) -> Self {
        Self::new(status, "invalid_response", message).with_source(cause)
    }

    pub(crate) fn invalid_request(cause: serde_json::Error) -> Self {
        Self::new(
            0,
            "invalid_request",
            format!("The request could not be written as JSON: {cause}"),
        )
        .with_source(cause)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn StdError + 'static))
    }
}
