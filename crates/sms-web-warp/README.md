# sms-web-warp

[Warp](https://github.com/seanmonstar/warp) adapter for [smskit](https://github.com/ciresnave/smskit): `webhook_filter` is one filter that serves every registered provider at `POST /webhooks/{provider}`.

```toml
[dependencies]
sms-web-warp = "0.6"
sms-core = "0.6"
warp = "0.4"
tokio = { version = "1", features = ["macros", "rt"] }

[dev-dependencies]
warp = { version = "0.4", features = ["test"] }
```

Build the filter from an `AppState` that holds an `InboundRegistry` and serve it with `warp::serve`. A provider name the registry does not know gets a 404:

```rust
use sms_core::InboundRegistry;
use sms_web_warp::{AppState, webhook_filter};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let filter = webhook_filter(AppState { registry: InboundRegistry::new() });

    let response = warp::test::request()
        .method("POST")
        .path("/webhooks/plivo")
        .reply(&filter)
        .await;
    assert_eq!(response.status().as_u16(), 404);
}
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
