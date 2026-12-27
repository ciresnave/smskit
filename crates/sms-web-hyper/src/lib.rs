//! Hyper integration for smskit: [`handle_webhook`] serves paths of the form `/webhooks/{provider}`, and [`make_service`] wraps it as a service.

use http_body_util::{BodyExt, Full};
use hyper::{HeaderMap, Request, Response, StatusCode, Uri};
use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{HeaderConverter, ResponseConverter, WebhookProcessor};
use std::convert::Infallible;

type HyperServiceFuture = std::pin::Pin<
    Box<dyn std::future::Future<Output = Result<Response<Full<bytes::Bytes>>, Infallible>> + Send>,
>;

#[derive(Clone)]
pub struct AppState {
    pub registry: InboundRegistry,
}

/// Hyper-specific header converter
pub struct HyperHeaderConverter;

impl HeaderConverter for HyperHeaderConverter {
    type HeaderType = HeaderMap;

    fn to_generic_headers(headers: &Self::HeaderType) -> Headers {
        headers
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_string(),
                    v.to_str().unwrap_or_default().to_string(),
                )
            })
            .collect()
    }
}

/// Hyper-specific response converter
pub struct HyperResponseConverter;

impl ResponseConverter for HyperResponseConverter {
    type ResponseType = Response<Full<bytes::Bytes>>;

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let status = StatusCode::from_u16(response.status.as_u16())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        Response::builder()
            .status(status)
            .header("content-type", response.content_type)
            .body(Full::new(bytes::Bytes::from(response.body)))
            .unwrap()
    }
}

/// Extract provider from URI path
fn extract_provider_from_path(uri: &Uri) -> Option<String> {
    let path = uri.path();
    // Expected format: /webhooks/{provider}
    path.strip_prefix("/webhooks/")
        .map(|stripped| stripped.to_string())
}

/// Unified webhook handler for raw Hyper
pub async fn handle_webhook(
    req: Request<hyper::body::Incoming>,
    state: AppState,
) -> Result<Response<Full<bytes::Bytes>>, Infallible> {
    // Extract provider from path
    let provider = match extract_provider_from_path(req.uri()) {
        Some(p) => p,
        None => {
            return Ok(Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("content-type", "application/json")
                .body(Full::new(bytes::Bytes::from(r#"{"error":"Invalid path"}"#)))
                .unwrap());
        }
    };

    // Get headers before consuming the request
    let generic_headers = HyperHeaderConverter::to_generic_headers(req.headers());

    // Read the body
    let body_bytes = match req.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => {
            return Ok(Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("content-type", "application/json")
                .body(Full::new(bytes::Bytes::from(
                    r#"{"error":"Failed to read body"}"#,
                )))
                .unwrap());
        }
    };

    let processor = WebhookProcessor::new(state.registry);
    let response = processor.process_webhook(&provider, generic_headers, &body_bytes);
    Ok(HyperResponseConverter::from_webhook_response(response))
}

/// Helper function to create a Hyper service
pub fn make_service(
    state: AppState,
) -> impl Fn(Request<hyper::body::Incoming>) -> HyperServiceFuture + Clone {
    move |req| {
        let state = state.clone();
        Box::pin(handle_webhook(req, state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use sms_core::{Headers, InboundMessage, InboundRegistry, InboundWebhook, SmsError};
    use std::sync::Arc;

    /// Accepts any body and echoes it as the message text.
    struct Echo;

    impl InboundWebhook for Echo {
        fn provider(&self) -> &'static str {
            "echo"
        }

        fn parse_inbound(&self, _h: &Headers, body: &[u8]) -> Result<InboundMessage, SmsError> {
            Ok(InboundMessage {
                id: Some("echo-id".into()),
                from: "+1111".into(),
                to: "+2222".into(),
                text: String::from_utf8_lossy(body).into_owned(),
                timestamp: None,
                provider: "echo",
                raw: serde_json::json!({}),
            })
        }
    }

    /// Verification passes only when the request carries `x-token: ok`.
    struct NeedsToken;

    impl InboundWebhook for NeedsToken {
        fn provider(&self) -> &'static str {
            "needs-token"
        }

        fn parse_inbound(&self, _h: &Headers, _b: &[u8]) -> Result<InboundMessage, SmsError> {
            Err(SmsError::Invalid("cannot parse this".into()))
        }

        fn verify(&self, headers: &Headers, _b: &[u8]) -> Result<(), SmsError> {
            if headers.iter().any(|(k, v)| k == "x-token" && v == "ok") {
                Ok(())
            } else {
                Err(SmsError::Auth("missing token".into()))
            }
        }
    }

    fn registry() -> InboundRegistry {
        InboundRegistry::new()
            .with(Arc::new(Echo))
            .with(Arc::new(NeedsToken))
    }

    use hyper_util::rt::TokioIo;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    /// Serve one connection with `handle_webhook` and return the raw HTTP reply.
    async fn roundtrip(path: &str, extra_header: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = AppState {
            registry: registry(),
        };
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let svc = hyper::service::service_fn(move |req| handle_webhook(req, state.clone()));
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), svc)
                .await;
        });
        let mut conn = TcpStream::connect(addr).await.unwrap();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{extra_header}Content-Length: 5\r\n\r\nhello"
        );
        conn.write_all(request.as_bytes()).await.unwrap();
        let mut out = String::new();
        conn.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn known_provider_returns_200_json_with_normalized_message() {
        let out = roundtrip("/webhooks/echo", "").await;
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
        assert!(
            out.to_lowercase()
                .contains("content-type: application/json"),
            "{out}"
        );
        assert!(out.contains("echo-id"), "{out}");
        assert!(out.contains("hello"), "{out}");
    }

    #[tokio::test]
    async fn unknown_provider_returns_404() {
        let out = roundtrip("/webhooks/nope", "").await;
        assert!(out.starts_with("HTTP/1.1 404"), "{out}");
        assert!(out.contains("unknown provider"), "{out}");
    }

    #[tokio::test]
    async fn path_outside_webhooks_returns_404_invalid_path() {
        let out = roundtrip("/other", "").await;
        assert!(out.starts_with("HTTP/1.1 404"), "{out}");
        assert!(out.contains("Invalid path"), "{out}");
    }

    #[tokio::test]
    async fn failed_verification_returns_401() {
        let out = roundtrip("/webhooks/needs-token", "").await;
        assert!(out.starts_with("HTTP/1.1 401"), "{out}");
    }

    #[tokio::test]
    async fn request_headers_reach_the_provider() {
        let out = roundtrip("/webhooks/needs-token", "x-token: ok\r\n").await;
        // Verification passes, so the provider's parse error (400) is reached.
        assert!(out.starts_with("HTTP/1.1 400"), "{out}");
    }

    #[test]
    fn extract_provider_works() {
        let uri = "/webhooks/plivo".parse::<Uri>().unwrap();
        assert_eq!(extract_provider_from_path(&uri), Some("plivo".to_string()));

        let uri = "/other/path".parse::<Uri>().unwrap();
        assert_eq!(extract_provider_from_path(&uri), None);
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
