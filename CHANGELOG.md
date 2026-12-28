# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Removed

- **Breaking:** the Tide adapter: the `sms-web-tide` crate, the `tide` feature of `smskit` and `examples/frameworks/tide_server.rs`.

### Changed

- `PlivoConfig` and `TwilioConfig` read `verify_signatures` as `true` when a provider section leaves it out.
- In 0.5.0 the `AppConfig` documentation described the signature, body size, timeout, logging and rate limit settings as if smskit applied them; that was incorrect; it now says smskit loads them and the application applies them.

## [0.6.2] - 2026-12-28 (allocated by pm-assist; docs and tests, not breaking)

### Changed

- In 0.5.0 the README named the environment variable prefix `SMSKIT_` (`SMSKIT_SERVER__PORT`); that was incorrect; it now says `SMSKIT__` (`SMSKIT__SERVER__PORT`).
- In 0.5.0 the README ran the hyper example with `--features hyper`; that was incorrect; it now says `--features "hyper hyper-util"`.
- In 0.5.0 the README's Unified Dispatch, Fallback Chaining and Owned Requests snippets did not import `SmsClient`, so `send` did not resolve; that was incorrect; they now import it.
- In 0.5.0 the README status line and dependency pins said 0.4; that was incorrect; they now say 0.6.
- In 0.5.0 `examples/unified_webhook.rs` mounted the route `/webhooks/:provider`, which axum 0.8.9 rejects at startup; that was incorrect; it now mounts `/webhooks/{provider}`.
- In 0.5.0 the README said Plivo, Twilio and AWS SNS could be switched between seamlessly without changing application code; that was incorrect for webhook verification, which only Twilio performs; it now says which providers verify.

## [0.6.1] - 2026-12-27 (allocated by pm-assist; claims census, tests and docs)

### Changed

- The README shows the reply timestamp as the `time` crate serializes it.
- The earlier README wording for the reply timestamp (`"timestamp": "2024-12-30T12:34:56Z"`) was incorrect; it now shows the nine-number array the `time` crate serializes.

## [0.6.0] - 2026-12-26 (allocated by pm-assist; BREAKING: pre-1.0 minor bump; sms-web-poem handler)

### Fixed

- `sms-web-axum`: webhook replies carry the `Content-Type` the processor declares (`application/json`).
- `sms-web-poem`: `unified_webhook` is a Poem handler (`#[poem::handler]`) and mounts on a `poem::Route`.

### Changed

- README example links are absolute repository URLs, so they work on the crates.io page.

### Added

- Request-level tests for every web adapter (axum, actix-web, warp, poem, tide, rocket, hyper): known provider, unknown provider (404), failed verification (401) and headers reaching the provider.
- The 20 `rust,ignore` doc examples in `sms-core`, `sms-plivo`, `sms-twilio`, `sms-aws-sns` and `smskit` now compile (`no_run`) under `cargo test --doc`.

## [0.5.0] - 2026-12-25 (allocated by pm-assist; BREAKING: pre-1.0 minor bump; hotfix)

### Changed

- **Breaking:** `sms-twilio`: `verify` requires `webhook_url` unless verification is disabled explicitly with `TwilioClient::without_signature_verification()`; the signature compare is constant time.

## [0.4.1] - 2026-12-25 (allocated by pm-assist; docs only, not breaking)

### Changed
- README claims checked against code and tests; setup section.

## [0.4.0] - 2026-12-24 (allocated by pm-assist; BREAKING)

### Changed

- **Breaking:** every dependency moved to its latest stable release, including `poem` 3 (public in `sms-web-poem`), `reqwest` 0.13, `thiserror` 2 and `axum` 0.8 in `sms-plivo`.
- **Breaking:** `actix-web` is used without its default features. If you relied on smskit to enable them (HTTP/2, compression, cookies), enable them on your own `actix-web` dependency.
- CI actions updated; CI no longer publishes to crates.io or auto-merges pull requests.

### Added

- `LICENSE-APACHE`, matching the declared `MIT OR Apache-2.0`.

## [0.2.0] - 2024-12-30

### Added

- **Framework-Agnostic Architecture**: Complete redesign with universal web framework support
- **Multi-Framework Support**: Added adapters for 7+ web frameworks:
  - Axum (`sms-web-axum`)
  - Warp (`sms-web-warp`)
  - Actix-web (`sms-web-actix`)
  - Rocket (`sms-web-rocket`)
  - Tide (`sms-web-tide`)
  - Hyper (`sms-web-hyper`)
  - Poem (`sms-web-poem`)
  - Generic integration (`sms-web-generic`) for any framework
- **Enhanced Core Types**: Added `WebhookError`, `HttpStatus`, `WebhookResponse`
- **Comprehensive Examples**: Framework-specific examples for all supported frameworks
- **Production Documentation**: Enhanced README with architecture diagrams and usage examples

### Changed

- **Breaking**: Redesigned architecture with trait-based framework adapters
- **Breaking**: Enhanced webhook processing with structured error handling
- **Breaking**: Updated core types and interfaces for better ergonomics

### Fixed

- Resolved all clippy warnings across codebase
- Fixed move semantics issues in Plivo provider
- Improved error handling and type safety

## [0.1.0] - 2024-12-29

### Added

- Initial release with basic SMS functionality
- Plivo provider implementation
- Core traits and types
- Basic Axum integration
- Send SMS functionality
- Webhook processing foundation

[0.2.0]: https://github.com/yourusername/smskit/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/yourusername/smskit/releases/tag/v0.1.0
