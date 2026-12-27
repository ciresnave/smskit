# sms-web-hyper

[Hyper](https://hyper.rs/) adapter for [smskit](https://github.com/ciresnave/smskit): `handle_webhook` serves every registered provider at `POST /webhooks/{provider}` on a raw hyper connection.

```toml
[dependencies]
sms-web-hyper = "0.6"
sms-core = "0.6"
hyper = { version = "1", features = ["full"] }
hyper-util = { version = "0.1", features = ["tokio"] }
tokio = { version = "1", features = ["full"] }
```

Build an `AppState` that holds an `InboundRegistry`, then pass each request to `handle_webhook` from a hyper service. A provider name the registry does not know gets a 404:

```rust
use hyper_util::rt::TokioIo;
use sms_core::InboundRegistry;
use sms_web_hyper::{AppState, handle_webhook};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = AppState { registry: InboundRegistry::new() };

    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let service = hyper::service::service_fn(move |req| handle_webhook(req, state.clone()));
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(TokioIo::new(stream), service)
            .await;
    });

    let mut conn = TcpStream::connect(addr).await.unwrap();
    let request = "POST /webhooks/plivo HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    conn.read_to_string(&mut reply).await.unwrap();
    assert!(reply.starts_with("HTTP/1.1 404"), "{reply}");
}
```

Add each provider to the registry with `InboundRegistry::with`. See the [repository README](https://github.com/ciresnave/smskit) for provider setup and a complete server.

MIT OR Apache-2.0
