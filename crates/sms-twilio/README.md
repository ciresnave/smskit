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

See the [repository README](https://github.com/ciresnave/smskit) for sending and webhook examples.

MIT OR Apache-2.0
