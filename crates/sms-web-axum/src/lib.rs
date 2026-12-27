use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
};
use bytes::Bytes;
use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{HeaderConverter, ResponseConverter, WebhookProcessor};

#[derive(Clone)]
pub struct AppState {
    pub registry: InboundRegistry,
}

/// Axum-specific header converter
pub struct AxumHeaderConverter;

impl HeaderConverter for AxumHeaderConverter {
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

/// Axum-specific response converter
pub struct AxumResponseConverter;

impl ResponseConverter for AxumResponseConverter {
    type ResponseType = axum::response::Response;

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let status = axum::http::StatusCode::from_u16(response.status.as_u16())
            .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);

        // Send the declared Content-Type; a bare String body would be text/plain.
        (
            status,
            [(axum::http::header::CONTENT_TYPE, response.content_type)],
            response.body,
        )
            .into_response()
    }
}

/// Unified handler: POST /webhooks/{provider}
pub async fn unified_webhook(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let processor = WebhookProcessor::new(state.registry);
    let generic_headers = AxumHeaderConverter::to_generic_headers(&headers);
    let response = processor.process_webhook(&provider, generic_headers, &body);
    AxumResponseConverter::from_webhook_response(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, http::Request, routing::post};
    use sms_core::{InboundMessage, InboundWebhook, SmsError};
    use std::sync::Arc;
    use tower::ServiceExt;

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

    fn app() -> Router {
        let registry = InboundRegistry::new()
            .with(Arc::new(Echo))
            .with(Arc::new(NeedsToken));
        Router::new()
            .route("/webhooks/{provider}", post(unified_webhook))
            .with_state(AppState { registry })
    }

    async fn call(req: Request<Body>) -> (u16, Option<String>, String) {
        let resp = app().oneshot(req).await.unwrap();
        let status = resp.status().as_u16();
        let ct = resp
            .headers()
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_string());
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, ct, String::from_utf8(bytes.to_vec()).unwrap())
    }

    fn post_to(provider: &str, body: &'static str) -> Request<Body> {
        Request::post(format!("/webhooks/{provider}"))
            .body(Body::from(body))
            .unwrap()
    }

    #[tokio::test]
    async fn known_provider_returns_200_with_normalized_message() {
        let (status, _ct, body) = call(post_to("echo", "hello")).await;
        assert_eq!(status, 200);
        assert!(body.contains("echo-id"), "{body}");
        assert!(body.contains("hello"), "{body}");
    }

    #[tokio::test]
    async fn response_is_declared_json() {
        let (_s, ct, _b) = call(post_to("echo", "hello")).await;
        assert_eq!(ct.as_deref(), Some("application/json"));
    }

    #[tokio::test]
    async fn unknown_provider_returns_404() {
        let (status, _ct, body) = call(post_to("nope", "x")).await;
        assert_eq!(status, 404);
        assert!(body.contains("unknown provider"), "{body}");
    }

    #[tokio::test]
    async fn failed_verification_returns_401() {
        let (status, _ct, _b) = call(post_to("needs-token", "x")).await;
        assert_eq!(status, 401);
    }

    #[tokio::test]
    async fn request_headers_reach_the_provider() {
        let req = Request::post("/webhooks/needs-token")
            .header("x-token", "ok")
            .body(Body::from("x"))
            .unwrap();
        // Verification now passes, so the provider's parse error (400) is reached.
        let (status, _ct, _b) = call(req).await;
        assert_eq!(status, 400);
    }

    #[tokio::test]
    async fn get_is_not_routed() {
        let req = Request::get("/webhooks/echo").body(Body::empty()).unwrap();
        let (status, _ct, _b) = call(req).await;
        assert_eq!(status, 405);
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
