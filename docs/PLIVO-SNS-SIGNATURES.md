# Design note: Plivo and AWS SNS webhook signature verification

Status: **design only, no code.** For pm-ants to read before anything is built (security code). Read, not run.

## Today (origin/main 07d39db)

`InboundWebhook::verify(&self, headers, body)` in `sms-core` defaults to `Ok(())`. Only `sms-twilio` overrides it. `sms-plivo` and `sms-aws-sns` do not, so every Plivo and SNS webhook is accepted unauthenticated; the README says so (`--` in the provider table).

## What the providers sign

### Plivo (V3) — source read: https://www.plivo.com/docs/voice/concepts/signature-validation

- Headers: `X-Plivo-Signature-V3`, `X-Plivo-Signature-Ma-V3` (always the main account's Auth Token) and `X-Plivo-Signature-V3-Nonce`.
- Signed text: the full request URL (scheme, port, query string), then for POST the form parameters sorted by name (case-sensitive) with name and value appended, then the nonce. HMAC-SHA256 with the Auth Token as key, Base64-encoded.
- More than one active Auth Token: the header holds a comma-separated list; accept if any entry matches.
- Replay: the page only says the unique nonce "can help protect" against replay; it gives no window.

**Unknown, must be settled before building:**
1. The page is the **Voice** page. No SMS-specific signature page exists in Plivo's docs index (`llms.txt`); the guessed `/docs/sms/...` path returns 404. Whether Plivo signs **SMS** callbacks the same way is not established by the docs I read.
2. The separators in the signed text. The worked example shows `.` between URL, parameters and nonce, the prose names none, and the example is internally inconsistent (`CallUUID` vs `CallUuid`, an unlisted `Caller` field). The Plivo SDK source (`validate_v3_signature`) settles it; not read yet.
3. Standard or URL-safe Base64: not stated.
4. Which URL: Plivo signs the URL **it called**. Behind a proxy, smskit sees a different scheme/host. The URL must be configured, not rebuilt from the request.

### AWS SNS — **not fetched; from the AWS documentation as I know it, to be confirmed against the current AWS page before building**

- Every SNS message (Notification, SubscriptionConfirmation, UnsubscribeConfirmation) carries `Signature`, `SignatureVersion` (`1` = SHA1withRSA, `2` = SHA256withRSA) and `SigningCertURL` in the JSON body. There is no signing header.
- The signed text is a fixed list of fields, each as `Name\nValue\n`, in a fixed order that differs for Notification and for the two confirmation types (`Subject` only when present).
- The key is the X.509 certificate at `SigningCertURL`. **That URL is attacker-controlled input**, so the check must require `https`, a host of the form `sns.<region>.amazonaws.com` (or `.amazonaws.com.cn`), and a `.pem` path, before fetching anything.

## Failure modes to design against

| Mode | Required behaviour |
|---|---|
| No credential or URL configured | **Fail closed**: `verify` errors, not `Ok`. Verification is opt-out by an explicit `.insecure_skip_verification()`-style call, never by omission. This is a **breaking** change for anyone who relies on today's open behaviour. |
| Header missing, empty or malformed Base64 | `SmsError::Auth`, same message for every cause (no oracle). |
| Signature mismatch | `SmsError::Auth`; compare in constant time (`subtle` or `hmac::Mac::verify_slice`, never a plain string comparison). |
| Body changed after parsing | Verify against the raw bytes the framework received, before any decoding. Today `verify` gets `&[u8]`, which fits. |
| Replay | Plivo: keep a short, bounded nonce cache (reject a seen nonce inside a window). SNS: reject a `Timestamp` older than a window. Both need a decision; see questions. |
| SNS `SigningCertURL` pointing elsewhere (SSRF, forged cert) | Reject before any request is made; never follow redirects; cap response size; cache the parsed certificate by URL. |
| SNS cert fetch fails or is slow | Fail closed with `SmsError::Auth`; do not block the webhook handler longer than a short timeout. `verify` is synchronous today, and fetching a certificate is I/O: this needs an async path or a pre-fetched, cached certificate. |
| Unknown `SignatureVersion` | Reject. |
| SNS SubscriptionConfirmation | Verify first; only a verified message may be confirmed by visiting `SubscribeURL`. |

## Tests, written red first (each breaks the code and must fail by name)

Plivo, with a vector computed once from the SDK (not by our own code):
- `plivo_verify_accepts_correct_signature` (known vector)
- `plivo_verify_rejects_wrong_signature`, `plivo_verify_rejects_missing_header`, `plivo_verify_rejects_modified_param`
- `plivo_verify_sorts_params_case_sensitively` (uppercase before lowercase)
- `plivo_verify_accepts_any_of_comma_separated_signatures`
- `plivo_verify_fails_closed_without_configured_url`
- `plivo_verify_rejects_replayed_nonce` (once the replay decision is made)

SNS, with a self-generated test certificate and key (no network):
- `sns_verify_accepts_valid_notification_v1_and_v2`
- `sns_verify_rejects_tampered_message`, `sns_verify_rejects_unknown_signature_version`
- `sns_verify_rejects_cert_url_not_amazonaws` (plain http, wrong host, wrong path; **no request is attempted**, asserted with a fetcher that panics if called)
- `sns_verify_signs_subject_only_when_present`
- `sns_verify_rejects_old_timestamp`
- `sns_subscription_confirmation_not_followed_when_unverified`

## Dependencies (latest on crates.io, per the standing rule)

`hmac` and `sha2` (Plivo), `base64`, `subtle`; SNS RSA verification via `rsa` plus an X.509 parser (`x509-cert`), or `aws-lc-rs`/`ring`. `reqwest` is already used. Each addition must pass `cargo deny` (licences, advisories); a pure-Rust RSA crate is the likely place for a licence or advisory surprise, so check before choosing.

## Questions for pm-ants

1. **Fail closed is a breaking change** (today's Plivo/SNS users get a new error until configured). Accept for the next breaking version, or ship it opt-in first?
2. **Replay window:** build it in the first change, or defer? (Plivo nonce cache needs state in the client.)
3. **`verify` is synchronous.** SNS certificate fetching is I/O. Change the trait (breaking) or require the certificate to be configured/pre-fetched?
4. **Plivo SMS:** may I ask for one real SMS callback sample (headers and body) from an account to confirm the V3 text for SMS, or accept the SDK source as the authority?

- lane: smsant
