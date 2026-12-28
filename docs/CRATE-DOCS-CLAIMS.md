# Crate documentation claims census

Claims in the crate-level docs (`//!`) of `crates/*/src/lib.rs` at `74d4de6`, with the test that covers each (by name) or a named hand check, or **UNTESTED** with the reason. The crate `README.md` files are outside this census; the root `README.md` is covered by `docs/README-CLAIMS.md`. The five adapters `sms-web-actix`, `-hyper`, `-poem`, `-tide` and `-warp` carry a one-line crate doc that names the route the adapter registers; `sms-web-axum` documents its items only.

**Read, not run:** test names come from reading the source; the suite passed at `74d4de6` (gate: fmt, clippy `-D warnings`, test, deny all 0).

| # | Crate | Claim | Covered by | Status |
|---|---|---|---|---|
| 1 | `sms-core` | Lists `SmsClient`, `InboundWebhook`, `SmsRouter`, `FallbackClient` and common types | `pub trait SmsClient` (lib.rs:362), `pub trait InboundWebhook` (:391), `pub struct SmsRouter` (:509), `pub struct FallbackClient` (:634) | hand check: `grep -n "pub trait SmsClient\|pub trait InboundWebhook\|pub struct SmsRouter\|pub struct FallbackClient" crates/sms-core/src/lib.rs` prints four lines |
| 2 | `sms-core` | The four code examples (send, owned request, router, fallback) compile | `cargo test --doc -p sms-core` compiles them (`no_run`) | tested (compiled, not run) |
| 3 | `sms-core` | `OwnedSendRequest` can be held across `.await` and borrowed back with `as_ref()` | `owned_send_request_as_ref_roundtrip` (`sms-core`), `owned_request_can_be_borrowed_for_send` (`sms-aws-sns`) | tested (the borrow; holding across an await is the type's `'static` shape, not asserted) |
| 4 | `sms-core` | `SmsRouter::send_via` dispatches to the named provider without provider crate imports | `router_send_via_dispatches_correctly`, `router_send_via_unknown_provider_errors` | tested |
| 5 | `sms-core` | `FallbackClient` tries each provider in order and returns the first success | `fallback_returns_first_success`, `fallback_skips_failing_provider`, `fallback_all_fail_returns_summary` | tested |
| 6 | `sms-plivo` | Send example compiles; `from_env()` reads `PLIVO_AUTH_ID` and `PLIVO_AUTH_TOKEN` | `cargo test --doc -p sms-plivo`; `from_env_scenarios` | tested |
| 7 | `sms-plivo` | Send posts the message to Plivo | `plivo_send_posts_json_to_the_message_path_with_basic_auth_and_returns_the_uuid`, `plivo_send_reports_a_provider_error_status` (`tests/real_providers.rs`) | tested (local one-shot server) |
| 8 | `sms-twilio` | Send example compiles; `from_env()` reads `TWILIO_ACCOUNT_SID` and `TWILIO_AUTH_TOKEN` | `cargo test --doc -p sms-twilio`; `from_env_scenarios` | tested |
| 9 | `sms-twilio` | Send posts the message to Twilio | `twilio_send_posts_a_form_to_the_messages_path_with_basic_auth_and_returns_the_sid`, `twilio_send_reports_a_provider_error_status` (`tests/real_providers.rs`) | tested (local one-shot server) |
| 10 | `sms-twilio` | Request signature verification uses HMAC-SHA1 | `signature_computation_matches_twilio_spec`, `verify_succeeds_with_correct_signature`, `verify_fails_with_wrong_signature`, `verify_fails_when_signature_missing` | tested |
| 11 | `sms-twilio` | Verification needs the webhook URL (`with_webhook_url`); without it `verify` returns an error unless `without_signature_verification` is called | `verify_requires_webhook_url_unless_disabled`, `verify_can_be_disabled_explicitly` | tested |
| 12 | `sms-twilio` | The signature comparison is constant time | `Mac::verify_slice` at `crates/sms-twilio/src/lib.rs:321-327`; `verify_rejects_signature_that_is_not_base64`, `verify_rejects_a_signature_of_the_wrong_length` cover the inputs | hand check: `grep -n "verify_slice" crates/sms-twilio/src/lib.rs` prints the comparison; timing itself is not measured here (UNTESTED as a timing property) |
| 13 | `sms-aws-sns` | Send example compiles; `from_env()` reads `AWS_REGION` (or `AWS_DEFAULT_REGION`), `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | `cargo test --doc -p sms-aws-sns`; `from_env_scenarios` | tested |
| 14 | `sms-aws-sns` | Send publishes through AWS SNS `Publish` | none: `AwsSnsClient::new` builds the SDK config with no endpoint override, so no local fake can receive the call | UNTESTED; hand check with a live AWS account: `AwsSnsClient::from_env()?.send(...)` to a number you own, read `SendResponse.id` |
| 15 | `sms-aws-sns` | Delivery status webhook parsing; subscription confirmation handling | `webhook_parsing_delivery_report`, `webhook_parsing_subscription_confirmation`, `webhook_parsing_invalid_json`, `webhook_parsing_unknown_type_errors` | tested |
| 16 | `sms-aws-sns` | Standard AWS credential management (`with_default_credentials`) | none: resolves the AWS default credential chain of the machine it runs on | UNTESTED; hand check: on a host with a profile or role, `AwsSnsClient::with_default_credentials("us-east-1").await` then one send |
| 17 | `sms-web-generic` | `WebhookProcessor` runs verify, then parse, then respond, for any framework | `known_provider_returns_200`, `unknown_provider_returns_404`, `verification_failure_returns_401`, `parse_failure_returns_400`, `processor_passes_headers_to_provider` | tested |
| 18 | `sms-web-generic` | Adapters convert native request and response types through `HeaderConverter` and `ResponseConverter` | each adapter's request tests: `known_provider_returns_200_json_with_normalized_message`, `request_headers_reach_the_provider` (axum and actix: `known_provider_returns_200_with_normalized_message`) | tested (in-process requests) |
| 19 | `sms-web-rocket` | Rocket web framework integration for webhook processing | `known_provider_returns_200_json_with_normalized_message`, `unknown_provider_returns_404`, `failed_verification_returns_401`, `request_headers_reach_the_provider` | tested |
| 20 | `sms-web-axum` | The handler doc shows the route as `POST /webhooks/{provider}` | the route is mounted as `/webhooks/{provider}` (`lib.rs:122`) and the request tests send to `/webhooks/echo` | hand check: `grep -n "webhooks/" crates/sms-web-axum/src/lib.rs` prints `{provider}` in the doc and in the route |
| 21 | `sms-web-actix` | Crate doc: configure_routes registers `POST /webhooks/{provider}` | `known_provider_returns_200_with_normalized_message` (`/webhooks/echo`), `unknown_provider_returns_404` | tested |
| 22 | `sms-web-hyper` | Crate doc: `handle_webhook` serves `/webhooks/{provider}` | `known_provider_returns_200_json_with_normalized_message` (`/webhooks/echo`), `unknown_provider_returns_404` | tested |
| 23 | `sms-web-poem` | Crate doc: `unified_webhook` mounts at `/webhooks/:provider` | `known_provider_returns_200_json_with_normalized_message` (mounted at `/webhooks/:provider`), `unknown_provider_returns_404` | tested |
| 24 | `sms-web-tide` | Crate doc: `configure_routes` registers `POST /webhooks/:provider` | `known_provider_returns_200_json_with_normalized_message`, `unknown_provider_returns_404` | tested |
| 25 | `sms-web-warp` | Crate doc: `webhook_filter` matches `POST /webhooks/{provider}` | `known_provider_returns_200_json_with_normalized_message` (`POST /webhooks/echo`), `unknown_provider_returns_404` | tested |

## Live checks for AWS SNS (hand-check recipes; not run for this census)

Both need an AWS account with SNS SMS enabled (sandbox accounts can send only to verified numbers).

1. Send (claim 14): set `AWS_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`; in a scratch crate depending on `sms-core` and `sms-aws-sns`, call `AwsSnsClient::from_env()?.send(SendRequest { to: "<a number you own>", from: "<sender>", text: "check" }).await?`. Expected: `Ok`, `response.provider == "aws-sns"`, a non-empty `response.id`, and the message in the SNS delivery logs.
2. Default credentials (claim 16): unset the three variables, set `AWS_PROFILE` (or run on a host with a role), call `AwsSnsClient::with_default_credentials("us-east-1").await` and repeat the send. Expected: the same result.

## Manifest descriptions

The `description` of each of the 13 manifests, and what covers it. Read, not run.

| Package | Claim | Covered by |
|---|---|---|
| `smskit` | multi-provider toolkit, framework-agnostic webhook processing | `the_three_providers_register_under_the_names_in_the_readme_webhook_urls`, `each_real_provider_answers_200_through_the_processor_for_its_own_payload` |
| `sms-core` | common traits and types | claims 1 and 4 |
| `sms-plivo` | Plivo backend | claim 7 |
| `sms-twilio` | Twilio SMS provider | claim 9 |
| `sms-aws-sns` | AWS SNS SMS provider | claim 15 (webhooks); send is claim 14, UNTESTED |
| `sms-web-generic` | framework-agnostic webhook processing | claim 17 |
| `sms-web-axum` | one webhook endpoint for multiple providers | claim 20 and the request tests of claim 18 |
| `sms-web-actix` | Actix-web adapter | claim 21 |
| `sms-web-hyper` | Hyper adapter, raw HTTP | claim 22 |
| `sms-web-poem` | Poem adapter | claim 23 |
| `sms-web-rocket` | Rocket adapter | claim 19 |
| `sms-web-tide` | Tide adapter | claim 24 |
| `sms-web-warp` | Warp adapter | claim 25 |

## Counts

25 claims: 20 tested, 3 hand checks, 2 UNTESTED with a named reason (SNS send and SNS default credentials need a live AWS account).

- lane: smsant
