//! Warp integration for smskit: [`webhook_filter`] matches `POST /webhooks/{provider}`.

use bytes::Bytes;
use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{HeaderConverter, ResponseConverter, WebhookProcessor};
use warp::{Filter, Rejection, Reply, http::HeaderMap, hyper::StatusCode};

#[derive(Clone)]
pub struct AppState {
    pub registry: InboundRegistry,
}

/// Warp-specific header converter
pub struct WarpHeaderConverter;

impl HeaderConverter for WarpHeaderConverter {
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

/// Warp-specific response converter
pub struct WarpResponseConverter;

impl ResponseConverter for WarpResponseConverter {
    type ResponseType = warp::reply::Response;

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let status = StatusCode::from_u16(response.status.as_u16())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        warp::reply::with_status(
            warp::reply::with_header(response.body, "content-type", response.content_type),
            status,
        )
        .into_response()
    }
}

/// Unified webhook handler for Warp
pub async fn unified_webhook_handler(
    provider: String,
    headers: HeaderMap,
    body: Bytes,
    state: AppState,
) -> Result<warp::reply::Response, Rejection> {
    let processor = WebhookProcessor::new(state.registry);
    let generic_headers = WarpHeaderConverter::to_generic_headers(&headers);
    let response = processor.process_webhook(&provider, generic_headers, &body);
    Ok(WarpResponseConverter::from_webhook_response(response))
}

/// Helper function to create a Warp filter for SMS webhooks
pub fn webhook_filter(
    state: AppState,
) -> impl warp::Filter<Extract = (warp::reply::Response,), Error = Rejection> + Clone {
    warp::path!("webhooks" / String)
        .and(warp::post())
        .and(warp::header::headers_cloned())
        .and(warp::body::bytes())
        .and(warp::any().map(move || state.clone()))
        .and_then(unified_webhook_handler)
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

    use warp::http::StatusCode;

    async fn call(method: &str, path: &str, token: bool) -> (StatusCode, String, String) {
        let filter = webhook_filter(AppState {
            registry: registry(),
        });
        let mut req = warp::test::request()
            .method(method)
            .path(path)
            .body("hello");
        if token {
            req = req.header("x-token", "ok");
        }
        let resp = req.reply(&filter).await;
        let ct = resp
            .headers()
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        (
            resp.status(),
            ct,
            String::from_utf8(resp.body().to_vec()).unwrap(),
        )
    }

    #[tokio::test]
    async fn known_provider_returns_200_json_with_normalized_message() {
        let (status, ct, body) = call("POST", "/webhooks/echo", false).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(ct, "application/json");
        assert!(body.contains("echo-id"), "{body}");
        assert!(body.contains("hello"), "{body}");
    }

    #[tokio::test]
    async fn unknown_provider_returns_404() {
        let (status, _ct, body) = call("POST", "/webhooks/nope", false).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(body.contains("unknown provider"), "{body}");
    }

    #[tokio::test]
    async fn failed_verification_returns_401() {
        let (status, _ct, _b) = call("POST", "/webhooks/needs-token", false).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn request_headers_reach_the_provider() {
        // Verification passes, so the provider's parse error (400) is reached.
        let (status, _ct, _b) = call("POST", "/webhooks/needs-token", true).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
