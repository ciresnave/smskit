# sms-twilio

[Twilio](https://www.twilio.com/) backend for [smskit](https://github.com/ciresnave/smskit): `TwilioClient` sends SMS through the Twilio REST API and verifies inbound webhook signatures (HMAC-SHA1, constant-time comparison).

```toml
[dependencies]
sms-twilio = "0.6"
sms-core = "0.6"
```

`TwilioClient::new(account_sid, auth_token)` takes explicit credentials. `TwilioClient::from_env()` reads `TWILIO_ACCOUNT_SID` and `TWILIO_AUTH_TOKEN`.

Verifying a webhook needs the public URL Twilio calls. Without `with_webhook_url`, `verify` returns an error unless you call `without_signature_verification`:

```rust
use sms_core::InboundWebhook;
use sms_twilio::TwilioClient;

let client = TwilioClient::new("ACXXXXXXXX", "your_auth_token");
assert!(client.verify(&vec![], b"").is_err());

let client = client.without_signature_verification();
assert!(client.verify(&vec![], b"").is_ok());
```

With a webhook URL set, a request that carries no `X-Twilio-Signature` header does not verify. `parse_inbound` turns a form-encoded Twilio webhook body into an `InboundMessage`:

```rust
use sms_core::InboundWebhook;
use sms_twilio::TwilioClient;

let client = TwilioClient::new("ACXXXXXXXX", "your_auth_token")
    .with_webhook_url("https://example.com/webhooks/twilio");
let body = b"MessageSid=SM1&From=%2B14155551234&To=%2B10005551234&Body=hi";
assert!(client.verify(&vec![], body).is_err());

let message = client.parse_inbound(&vec![], body).unwrap();
assert_eq!(message.from, "+14155551234");
assert_eq!(message.text, "hi");
assert_eq!(message.provider, "twilio");
```

See the [repository README](https://github.com/ciresnave/smskit) for sending and webhook examples.

MIT OR Apache-2.0
