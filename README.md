# smskit -- Universal Multi-Provider SMS Toolkit for Rust

**Status:** v0.6.0 -- Complete framework-agnostic SMS abstraction with unified dispatch, fallback chaining, and support for every major Rust web framework.

## Why smskit?

Give your users the freedom to bring their own SMS provider while you code to a single, unified interface. Send through Plivo, Twilio or AWS SNS with the same calls, and switch between them without changing your application code. Webhook signature verification differs by provider; see the table under SMS Providers.

Includes universal web framework support, a unified dispatch router, fallback chaining, `from_env()` constructors, and owned request types for async ergonomics.

## Architecture

```
                        sms-core
                   (traits & types)
                   SmsClient trait
                   SmsRouter
                   FallbackClient
                         |
          +--------------+--------------+
          |              |              |
      sms-plivo     sms-twilio    sms-aws-sns
          |              |              |
          +--------------+--------------+
                         |
                  sms-web-generic
               (framework-agnostic
                webhook processing)
                         |
     +-------+-------+--+--+-------+-------+
     |       |       |     |       |       |
   Axum   Warp  Actix-web Rocket  Poem   Hyper  Tide
```

## Quick Start

### Setup

Add the crates you need and an async runtime (every call below is `async`):

```toml
[dependencies]
sms-core = "0.6"
sms-plivo = "0.6"   # and/or sms-twilio, sms-aws-sns
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

The snippets below show the calls only. Run them inside
`#[tokio::main] async fn main() -> Result<(), Box<dyn std::error::Error>>`.
Anything that implements the `SmsClient` trait (import it to call `.send()`)
can be passed to `SmsRouter::with` or wrapped in an `Arc` for `FallbackClient`.
`from_env()` returns a `Result`. `plivo_client`, `twilio_client`, `sns_client`,
`primary_client`, `backup_client` and `req` stand for clients and a `SendRequest`
you have already built. `SmsClient::send` returns `Result<SendResponse, SmsError>`.

### Sending SMS

```rust
use sms_core::{SendRequest, SmsClient};
use sms_plivo::PlivoClient;

// Create from explicit credentials...
let client = PlivoClient::new("auth_id", "auth_token");

// ...or from environment variables
let client = PlivoClient::from_env()?;

let response = client.send(SendRequest {
    to: "+14155551234",
    from: "+10005551234",
    text: "Hello from smskit!",
}).await?;

println!("Message sent with ID: {}", response.id);
```

### Unified Dispatch (one router for every provider)

```rust
use sms_core::{SmsRouter, SendRequest, SmsClient};

let router = SmsRouter::new()
    .with("plivo", plivo_client)
    .with("twilio", twilio_client)
    .with("aws-sns", sns_client)
    .default_provider("plivo");

// Dispatch by name:
router.send_via("twilio", req.clone()).await?;

// Or use the default:
router.send(req).await?;
```

### Fallback Chaining

```rust
use sms_core::{FallbackClient, SmsClient};
use std::sync::Arc;

let client = FallbackClient::new(vec![
    Arc::new(primary_client),
    Arc::new(backup_client),
]);

// Tries primary first; on failure, tries backup.
let response = client.send(req).await?;
```

### Owned Requests for Async Contexts

```rust
use sms_core::{OwnedSendRequest, SmsClient};

// Owns its data -- can be held across .await points
let req = OwnedSendRequest::new("+14155551234", "+10005551234", "Hello!");
let response = client.send(req.as_ref()).await?;
```

`TwilioClient::new(account_sid, auth_token)` takes explicit credentials the same way; `AwsSnsClient::new(region, access_key_id, secret_access_key)` takes the AWS region and an IAM key pair.

### Environment-Based Construction

Every provider supports `from_env()`:

```rust
use sms_plivo::PlivoClient;       // reads PLIVO_AUTH_ID, PLIVO_AUTH_TOKEN
use sms_twilio::TwilioClient;     // reads TWILIO_ACCOUNT_SID, TWILIO_AUTH_TOKEN
use sms_aws_sns::AwsSnsClient;    // reads AWS_REGION, AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY

let plivo = PlivoClient::from_env()?;
let twilio = TwilioClient::from_env()?;
let aws = AwsSnsClient::from_env()?;
```

### Receiving SMS (Webhooks)

All frameworks receive the same normalized `InboundMessage` (defined in `sms-core`):

```json
{
  "id": "abc-123",
  "from": "+1234567890",
  "to": "+0987654321",
  "text": "Hello World",
  "timestamp": [2024, 365, 12, 34, 56, 0, 0, 0, 0],
  "provider": "plivo",
  "raw": { ... }
}
```

`timestamp` is the `time` crate's serde form of an `OffsetDateTime`: year, ordinal day, hour, minute, second, nanosecond, then the offset's hours, minutes and seconds (`null` when the provider sends none).

**Webhook URLs:**

- POST `http://yourserver.com/webhooks/plivo`
- POST `http://yourserver.com/webhooks/twilio`
- POST `http://yourserver.com/webhooks/aws-sns`

To receive Twilio webhooks, build the client with `TwilioClient::new(sid, token).with_webhook_url("<the public URL Twilio calls>")` (`with_webhook_url` also works on a client from `from_env()`), or turn verification off with `.without_signature_verification()`. Without either, verifying a Twilio webhook returns an error.

To try it, run `cargo run --example unified_webhook` from the repository root. It needs no environment variables, listens on `0.0.0.0:3000`, and registers only Plivo (with placeholder credentials), so `POST /webhooks/plivo` with a form body such as `From=%2B14155551234&To=%2B10005551234&Text=hi&MessageUUID=u1` returns the normalized message as JSON.

The URLs exist once you mount a web adapter. With Axum (`sms-web-axum = "0.6"`, `axum = "0.8"` and tokio's `net` feature in `[dependencies]`), as in `examples/unified_webhook.rs`:

```rust
use axum::{Router, routing::post};
use sms_core::InboundRegistry;
use sms_web_axum::{AppState, unified_webhook};
use std::sync::Arc;

// Register every provider you receive from; the registry key is the provider's name.
let registry = InboundRegistry::new()
    .with(Arc::new(plivo))
    .with(Arc::new(twilio))
    .with(Arc::new(aws));
let app = Router::new()
    .route("/webhooks/{provider}", post(unified_webhook))
    .with_state(AppState { registry });

let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
axum::serve(listener, app).await?;
```

## SMS Providers

| Provider | Crate | Send | Webhooks | Signature Verification | `from_env()` |
|----------|-------|------|----------|------------------------|--------------|
| **Plivo** | `sms-plivo` | Yes | Yes | -- | Yes |
| **Twilio** | `sms-twilio` | Yes | Yes | HMAC-SHA1 | Yes |
| **AWS SNS** | `sms-aws-sns` | Yes | Yes | -- | Yes |

`--` means smskit does not verify the webhook signature for that provider; verify it yourself before trusting a payload. Only Twilio verifies: `sms-plivo` and `sms-aws-sns` accept every request, and each crate README shows that in a code block that runs as a doctest.

## Supported Frameworks

| Framework | Crate | Example |
|-----------|-------|---------|
| **Axum** | `sms-web-axum` | [Example](https://github.com/ciresnave/smskit/blob/main/examples/unified_webhook.rs) |
| **Warp** | `sms-web-warp` | [Example](https://github.com/ciresnave/smskit/blob/main/examples/frameworks/warp_server.rs) |
| **Actix-web** | `sms-web-actix` | [Example](https://github.com/ciresnave/smskit/blob/main/examples/frameworks/actix_server.rs) |
| **Rocket** | `sms-web-rocket` | [Source only](https://github.com/ciresnave/smskit/blob/main/examples/frameworks/rocket_server.rs) (not a `cargo run --example` target) |
| **Tide** | `sms-web-tide` | [Source only](https://github.com/ciresnave/smskit/blob/main/examples/frameworks/tide_server.rs) (not a `cargo run --example` target); tide itself is unmaintained |
| **Poem** | `sms-web-poem` | -- |
| **Hyper** | `sms-web-hyper` | [Example](https://github.com/ciresnave/smskit/blob/main/examples/frameworks/hyper_server.rs) |
| **Generic** | `sms-web-generic` | [DIY Integration](https://github.com/ciresnave/smskit/blob/main/examples/frameworks/generic_integration.rs) |
| **Your Framework** | DIY | Use `sms-web-generic`! |

## Running Examples

Run these from the repository root (`git clone https://github.com/ciresnave/smskit`).

```bash
# Generic integration (works everywhere)
cargo run --example generic_integration

# Framework-specific
cargo run --example unified_webhook
cargo run --example warp_server --features warp
cargo run --example actix_server --features actix-web
cargo run --example hyper_server --features "hyper hyper-util"
```

## Configuration

Copy `config/default.toml` from the repository and adjust for your environment. Configuration loads from:

1. Built-in defaults
2. `config/default.toml`
3. `config/{environment}.toml` (set `RUN_MODE=production`)
4. `config/local.toml` (gitignored)
5. `SMSKIT__` prefixed environment variables (a double underscore follows the prefix and separates nested keys, e.g. `SMSKIT__SERVER__PORT`)

These files and variables are read by `smskit::config::AppConfig::load()` (in the `smskit` crate, not listed in the dependencies above); the bundled examples do not call it.

## License

MIT OR Apache-2.0
