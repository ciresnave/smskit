# sms-web-actix

[Actix Web](https://actix.rs/) adapter for [smskit](https://github.com/ciresnave/smskit): `configure_routes` adds one handler that serves every registered provider at `POST /webhooks/{provider}`.

```toml
[dependencies]
sms-web-actix = "0.6"
sms-core = "0.6"
actix-web = "4"
```

Call `configure_routes` on your `App` and share an `AppData` that holds an `InboundRegistry`. A provider name the registry does not know gets a 404:

```rust
use actix_web::{App, test, web};
use sms_core::InboundRegistry;
use sms_web_actix::{AppData, configure_routes};

actix_web::rt::System::new().block_on(async {
    let data = web::Data::new(AppData { registry: InboundRegistry::new() });
    let app = test::init_service(App::new().app_data(data).configure(configure_routes)).await;

    let request = test::TestRequest::post().uri("/webhooks/plivo").to_request();
    let response = test::call_service(&app, request).await;
    assert_eq!(response.status().as_u16(), 404);
});
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
