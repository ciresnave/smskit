# sms-plivo

[Plivo](https://www.plivo.com/) backend for [smskit](https://github.com/ciresnave/smskit): `PlivoClient` sends SMS through the Plivo REST API and parses inbound webhook posts.

```toml
[dependencies]
sms-plivo = "0.6"
sms-core = "0.6"
```

`PlivoClient::new(auth_id, auth_token)` takes explicit credentials. `PlivoClient::from_env()` reads `PLIVO_AUTH_ID` and `PLIVO_AUTH_TOKEN`.

`parse_inbound` turns a form-encoded Plivo webhook body into an `InboundMessage`:

```rust
use sms_core::InboundWebhook;
use sms_plivo::PlivoClient;

let client = PlivoClient::new("auth_id", "auth_token");
let body = b"From=%2B14155551234&To=%2B10005551234&Text=hi&MessageUUID=u1";
let message = client.parse_inbound(&vec![], body).unwrap();
assert_eq!(message.from, "+14155551234");
assert_eq!(message.text, "hi");
assert_eq!(message.provider, "plivo");
assert!(client.verify(&vec![], b"unsigned").is_ok());
```

smskit does not verify Plivo webhook signatures: `verify` accepts every request. Verify them yourself before trusting a payload. See the [repository README](https://github.com/ciresnave/smskit) for sending and webhook examples.

MIT OR Apache-2.0
