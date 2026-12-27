# sms-web-poem

[Poem](https://github.com/poem-web/poem) adapter for [smskit](https://github.com/ciresnave/smskit): `unified_webhook` is one handler that serves every registered provider at `POST /webhooks/:provider`.

```toml
[dependencies]
sms-web-poem = "0.6"
sms-core = "0.6"
poem = "3"
```

Mount the handler on a route with a `:provider` segment (poem uses a leading colon) and attach an `AppState` that holds an `InboundRegistry`. A provider name the registry does not know gets a 404:

```rust
use poem::{Endpoint, EndpointExt, Request, Route, http::Method, post};
use sms_core::InboundRegistry;
use sms_web_poem::{AppState, unified_webhook};

#[tokio::main]
async fn main() {
    let app = Route::new()
        .at("/webhooks/:provider", post(unified_webhook))
        .data(AppState { registry: InboundRegistry::new() });

    let request = Request::builder()
        .method(Method::POST)
        .uri("/webhooks/plivo".parse().unwrap())
        .finish();
    let response = app.call(request).await.unwrap();
    assert_eq!(response.status().as_u16(), 404);
}
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
