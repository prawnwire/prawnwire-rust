//! The blocking client, for code with no async runtime. It has the same resources and methods as the async
//! [`Prawnwire`](crate::Prawnwire), without the `.await`.
//!
//! Enable it with the `blocking` feature. Do not call it from async code: like every blocking HTTP client it
//! starts a runtime of its own, and it panics if it is created or dropped inside one.
//!
//! ```no_run
//! use prawnwire::blocking::Prawnwire;
//! use prawnwire::SendEmail;
//!
//! # fn run() -> Result<(), prawnwire::Error> {
//! let client = Prawnwire::new("pw_live_...")?;
//! let sent = client
//!     .emails
//!     .send(SendEmail::new("ada@example.com", "grace@example.org", "Welcome").with_text("Hi Grace."))?;
//! println!("queued {}", sent.message_id);
//! # Ok(())
//! # }
//! ```

use reqwest::header::{HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};

use crate::config::USER_AGENT;
use crate::error::{Error, Result};
use crate::request::{transport_error, RawResponse, Request};

/// What every resource shares: the configuration and the HTTP client.
#[derive(Debug)]
pub(crate) struct Inner {
    config: Config,
    authorization: HeaderValue,
    http: reqwest::blocking::Client,
}

impl Inner {
    fn new(config: Config) -> Result<Self> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            // The API does not redirect. Surface one as an error instead of following it with the key.
            .redirect(reqwest::redirect::Policy::none())
            // `None` turns the timeout off; the blocking client's own default would be 30 seconds.
            .timeout(config.timeout)
            .build()
            .map_err(|error| {
                Error::new(0, "network_error", "Could not create the HTTP client.")
                    .with_source(error.without_url())
            })?;
        Ok(Self {
            authorization: config.authorization()?,
            config,
            http,
        })
    }

    /// Sends a request and turns the answer into its result.
    pub(crate) fn execute<T>(&self, request: Request<T>) -> Result<T> {
        let timeout = self.config.timeout;
        let mut builder = self
            .http
            .request(request.method.clone(), request.url(&self.config.base_url))
            .header(AUTHORIZATION, self.authorization.clone())
            .header(ACCEPT, request.accept);
        for (name, value) in &request.headers {
            builder = builder.header(*name, value);
        }
        if let Some(body) = &request.body {
            builder = builder
                .header(CONTENT_TYPE, "application/json")
                .body(body.clone());
        }
        let response = builder
            .send()
            .map_err(|error| transport_error(error, timeout))?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response
            .bytes()
            .map_err(|error| transport_error(error, timeout))?
            .to_vec();
        request.finish(RawResponse {
            status,
            headers,
            body,
        })
    }
}

// Brings `Config` and `ClientOptions` into scope too.
define_api!(blocking);
