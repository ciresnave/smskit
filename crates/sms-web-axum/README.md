# sms-web-axum

[Axum](https://github.com/tokio-rs/axum) adapter for [smskit](https://github.com/ciresnave/smskit): `unified_webhook` is one handler that serves every registered provider at `POST /webhooks/{provider}`.

```toml
[dependencies]
sms-web-axum = "0.6"
sms-core = "0.6"
axum = "0.8"
```

Register the handler on a route with a `{provider}` segment (axum 0.8 uses braces, not a leading colon) and hand it an `AppState` that holds an `InboundRegistry`. A provider name the registry does not know gets a 404:

```rust
use axum::{Router, body::Body, http::Request, routing::post};
use sms_core::InboundRegistry;
use sms_web_axum::{AppState, unified_webhook};
use tower::ServiceExt;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let state = AppState { registry: InboundRegistry::new() };
    let app = Router::new()
        .route("/webhooks/{provider}", post(unified_webhook))
        .with_state(state);

    let request = Request::post("/webhooks/plivo").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status().as_u16(), 404);
}
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
