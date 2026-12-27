//! The official Rust client for the [Prawnwire](https://prawnwire.com) email API.
//!
//! It covers sending (single and batch), message activity, suppressions, account details, Newsletters contacts and
//! hooks, agent mailboxes with their mail, threads, keys and policy, agent webhooks, and the verification of
//! webhook signatures. It is async on [`reqwest`] with rustls; the `blocking` feature adds
//! a synchronous client in [`blocking`].
//!
//! # Send an email
//!
//! Create an API key in the Prawnwire console with the `email:send` scope, and send from an address on one of your
//! verified domains.
//!
//! ```no_run
//! use prawnwire::{Prawnwire, SendEmail};
//!
//! # async fn run() -> Result<(), prawnwire::Error> {
//! let client = Prawnwire::new("pw_live_...")?; // or Prawnwire::from_env()
//!
//! let sent = client
//!     .emails
//!     .send(
//!         SendEmail::new("Ada <ada@example.com>", "grace@example.org", "Welcome")
//!             .with_text("Hi Grace, welcome aboard.")
//!             .with_html("<p>Hi Grace, welcome aboard.</p>"),
//!     )
//!     .await?;
//! println!("queued {} at {}", sent.message_id, sent.submitted_at);
//! # Ok(())
//! # }
//! ```
//!
//! # Errors
//!
//! Every failure is one [`Error`] with a `status`, a `code`, a `message` and, on HTTP 429, a `retry_after`. The
//! client never retries on its own and never sleeps because of `retry_after`: a send has no idempotency key, so a
//! retry after a timeout can deliver the mail twice.
//!
//! # Optional values
//!
//! Where the API tells a missing property from a `null` one, so does this crate. A request property you do not set
//! is left out; one you clear is sent as `null` ([`ContactUpsert::clear_name`], [`FieldValue::Null`]). A response
//! property the API leaves out is `None`, and where it can also be `null` the type says so
//! ([`CreatedMailbox::mailbox_key`]). Unknown response properties are ignored, and an enumeration value this
//! version does not know is kept as `Other(text)`.
//!
//! # Webhooks
//!
//! [`webhooks::verify_signature`] checks the `Prawnwire-Signature` header of a delivery.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[macro_use]
mod resources;

#[cfg(feature = "blocking")]
#[cfg_attr(docsrs, doc(cfg(feature = "blocking")))]
pub mod blocking;
mod client;
mod config;
mod encode;
mod error;
mod generic;
mod ops;
mod ops_generic;
mod request;
mod types;
pub mod webhooks;

pub use client::*;
pub use config::{ClientOptions, API_KEY_ENV, DEFAULT_BASE_URL, DEFAULT_TIMEOUT};
pub use error::{Error, ErrorCode, Result};
pub use types::*;
