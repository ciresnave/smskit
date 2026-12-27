# sms-core

Core traits and types for [smskit](https://github.com/ciresnave/smskit), a multi-provider SMS toolkit: the `SmsClient` and `InboundWebhook` traits, `SmsRouter`, `FallbackClient`, and the request, response and error types.

```toml
[dependencies]
sms-core = "0.6"
```

`OwnedSendRequest` owns its strings, so it can be held across `.await` points. `as_ref()` borrows it as a `SendRequest`:

```rust
use sms_core::{OwnedSendRequest, SendRequest};

let owned = OwnedSendRequest::new("+14155551234", "+10005551234", "Hello!");
let borrowed: SendRequest<'_> = owned.as_ref();
assert_eq!(borrowed.to, "+14155551234");
assert_eq!(borrowed.from, "+10005551234");
assert_eq!(borrowed.text, "Hello!");
```

`InboundRegistry::with` takes an `Arc<dyn InboundWebhook>` and files it under the name its `provider()` returns. `verify` has a default that accepts every request; a provider overrides it to check a signature:

```rust
use sms_core::{Headers, InboundMessage, InboundRegistry, InboundWebhook, SmsError};
use std::sync::Arc;

struct Echo;

impl InboundWebhook for Echo {
    fn provider(&self) -> &'static str {
        "echo"
    }

    fn parse_inbound(&self, _headers: &Headers, body: &[u8]) -> Result<InboundMessage, SmsError> {
        Ok(InboundMessage {
            id: None,
            from: "+1".into(),
            to: "+2".into(),
            text: String::from_utf8_lossy(body).into_owned(),
            timestamp: None,
            provider: "echo",
            raw: serde_json::json!({}),
        })
    }
}

let registry = InboundRegistry::new().with(Arc::new(Echo));
let hook = registry.get("echo").unwrap();
assert!(hook.verify(&vec![], b"").is_ok());
assert!(registry.get("other").is_none());
```

Provider crates (`sms-plivo`, `sms-twilio`, `sms-aws-sns`) implement `SmsClient`; see the [repository README](https://github.com/ciresnave/smskit) for sending and webhook examples.

MIT OR Apache-2.0
