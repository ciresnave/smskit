//! Poem integration for smskit: mount [`unified_webhook`] at `/webhooks/:provider` with `post(...)` and give the route an [`AppState`] as data.

use bytes::Bytes;
use poem::{
    Request, Response, Result,
    http::{HeaderMap, StatusCode},
    web::{Data, Path},
};
use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{HeaderConverter, ResponseConverter, WebhookProcessor};

#[derive(Clone)]
pub struct AppState {
    pub registry: InboundRegistry,
}

/// Poem-specific header converter
pub struct PoemHeaderConverter;

impl HeaderConverter for PoemHeaderConverter {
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

/// Poem-specific response converter
pub struct PoemResponseConverter;

impl ResponseConverter for PoemResponseConverter {
    type ResponseType = Response;

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let status = StatusCode::from_u16(response.status.as_u16())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        Response::builder()
            .status(status)
            .header("content-type", response.content_type)
            .body(response.body)
    }
}

/// Unified webhook handler for Poem
#[poem::handler]
pub async fn unified_webhook(
    req: &Request,
    Path(provider): Path<String>,
    body: Bytes,
    Data(state): Data<&AppState>,
) -> Result<Response> {
    let processor = WebhookProcessor::new(state.registry.clone());
    let generic_headers = PoemHeaderConverter::to_generic_headers(req.headers());
    let response = processor.process_webhook(&provider, generic_headers, &body);
    Ok(PoemResponseConverter::from_webhook_response(response))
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

    use poem::{
        Endpoint, EndpointExt, IntoResponse, Request, Response, Route,
        http::{Method, StatusCode},
        post,
    };

    /// Sends one request through the mounted route, in process.
    async fn send(path: &str, token: Option<&str>, body: &'static str) -> Response {
        let app = Route::new()
            .at("/webhooks/:provider", post(unified_webhook))
            .data(AppState {
                registry: registry(),
            });
        let mut req = Request::builder()
            .method(Method::POST)
            .uri(path.parse().unwrap());
        if let Some(t) = token {
            req = req.header("x-token", t);
        }
        match app.call(req.body(body)).await {
            Ok(resp) => resp.into_response(),
            Err(err) => err.into_response(),
        }
    }

    #[tokio::test]
    async fn known_provider_returns_200_json_with_normalized_message() {
        let resp = send("/webhooks/echo", None, "hello").await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.content_type(), Some("application/json"));
        let body = resp.into_body().into_string().await.unwrap();
        assert!(body.contains("echo-id"), "{body}");
        assert!(body.contains("hello"), "{body}");
    }

    #[tokio::test]
    async fn unknown_provider_returns_404() {
        let resp = send("/webhooks/nope", None, "x").await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let body = resp.into_body().into_string().await.unwrap();
        assert!(body.contains("unknown provider"), "{body}");
    }

    #[tokio::test]
    async fn failed_verification_returns_401() {
        let resp = send("/webhooks/needs-token", None, "x").await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn request_headers_reach_the_provider() {
        let resp = send("/webhooks/needs-token", Some("ok"), "x").await;
        // Verification passes, so the provider's parse error (400) is reached.
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
