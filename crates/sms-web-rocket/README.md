# sms-web-rocket

[Rocket](https://rocket.rs/) adapter for [smskit](https://github.com/ciresnave/smskit): `unified_webhook` is one route that serves every registered provider at `POST /webhooks/<provider>`.

```toml
[dependencies]
sms-web-rocket = "0.6"
sms-core = "0.6"
rocket = "0.5"
```

Mount the route and manage an `AppState` that holds an `InboundRegistry`. A provider name the registry does not know gets a 404:

```rust
use rocket::{http::Status, local::blocking::Client, routes};
use sms_core::InboundRegistry;
use sms_web_rocket::{AppState, unified_webhook};

let rocket = rocket::build()
    .manage(AppState { registry: InboundRegistry::new() })
    .mount("/", routes![unified_webhook]);
let client = Client::tracked(rocket).unwrap();

let response = client.post("/webhooks/plivo").body("x").dispatch();
assert_eq!(response.status(), Status::NotFound);
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
