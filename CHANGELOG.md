# Changelog

All notable changes to this package are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the package follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-11

### Added

- `Prawnwire`, an async client on `reqwest` with rustls, and `prawnwire::blocking::Prawnwire` behind the `blocking`
  feature. Rust 1.88 and newer.
- All 46 operations of the API: `me`, `emails`, `suppressions`, `domains`, `members`, `plans`, `contacts`, `lists`,
  `fields`, `tags`, `hooks`, `agent_mailboxes` (with `messages` and `threads`) and `agent_webhooks`.
- Typed requests with builders and typed results. Unknown response fields are ignored and unknown enumeration values
  are kept as `Other(text)`. An omitted request property is told from an explicit `null` where the API does
  (`ContactUpsert::clear_name`, `FieldValue::Null`), and so is an absent response property from a `null` one
  (`CreatedMailbox::mailbox_key`).
- `Error` with `status`, `code` (an integer or a string), `message` and `retry_after`, read from the shape of the
  body for both error shapes of the API, plus `network_error`, `timeout`, `invalid_response` and `http_error`.
- `webhooks::verify_signature` for the `Prawnwire-Signature` header, with a constant time comparison.
- A `User-Agent` of `prawnwire-rust/<version>` on every request. The client never retries, and its `Debug` output
  and errors never show the API key.
