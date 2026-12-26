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

Provider crates (`sms-plivo`, `sms-twilio`, `sms-aws-sns`) implement `SmsClient`; see the [repository README](https://github.com/ciresnave/smskit) for sending and webhook examples.

MIT OR Apache-2.0
