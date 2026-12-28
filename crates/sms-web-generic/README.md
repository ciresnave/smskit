# sms-web-generic

Framework-agnostic webhook processing for [smskit](https://github.com/ciresnave/smskit). `WebhookProcessor` takes an `InboundRegistry` of providers and runs the verify, parse and respond steps for a request, returning a `WebhookResponse` that a framework adapter turns into its own response type.

```toml
[dependencies]
sms-web-generic = "0.6"
sms-core = "0.6"
```

`process_webhook(provider, headers, body)` takes the provider name from the URL path. A name that is not in the registry answers 404:

```rust
use sms_core::InboundRegistry;
use sms_web_generic::WebhookProcessor;

let processor = WebhookProcessor::new(InboundRegistry::new());
let response = processor.process_webhook("plivo", vec![], b"");
assert_eq!(response.status.as_u16(), 404);
assert!(response.body.contains("unknown provider"));
```

The adapter crates (`sms-web-axum`, `sms-web-actix`, `sms-web-warp` and others) wrap this processor for their framework. See the [repository README](https://github.com/ciresnave/smskit) for the provider webhook URLs.

MIT OR Apache-2.0
