# sms-web-tide

[Tide](https://github.com/http-rs/tide) adapter for [smskit](https://github.com/ciresnave/smskit): `configure_routes` adds one handler that serves every registered provider at `POST /webhooks/:provider`.

```toml
[dependencies]
sms-web-tide = "0.6"
sms-core = "0.6"
tide = "0.16"
async-std = { version = "1", features = ["attributes"] }
```

Create the app with `tide::with_state` and an `AppState` that holds an `InboundRegistry`, then call `configure_routes`. A provider name the registry does not know gets a 404:

```rust
use sms_core::InboundRegistry;
use sms_web_tide::{AppState, configure_routes};
use tide::http::{Method, Request};

#[async_std::main]
async fn main() {
    let mut app = tide::with_state(AppState { registry: InboundRegistry::new() });
    configure_routes(&mut app);

    let request = Request::new(Method::Post, "http://localhost/webhooks/plivo");
    let response: tide::http::Response = app.respond(request).await.unwrap();
    assert_eq!(u16::from(response.status()), 404);
}
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
