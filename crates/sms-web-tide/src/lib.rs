//! Tide integration for smskit: [`configure_routes`] registers `POST /webhooks/:provider`.

use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{HeaderConverter, ResponseConverter, WebhookProcessor};
use tide::{Request, Response, Result, StatusCode};

#[derive(Clone)]
pub struct AppState {
    pub registry: InboundRegistry,
}

/// Tide-specific header converter
pub struct TideHeaderConverter;

impl HeaderConverter for TideHeaderConverter {
    type HeaderType = Request<AppState>;

    fn to_generic_headers(req: &Self::HeaderType) -> Headers {
        req.iter()
            .map(|(name, values)| {
                let value = values
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                (name.as_str().to_string(), value)
            })
            .collect()
    }
}

/// Tide-specific response converter
pub struct TideResponseConverter;

impl ResponseConverter for TideResponseConverter {
    type ResponseType = Result<Response>;

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let status = StatusCode::try_from(response.status.as_u16())
            .unwrap_or(StatusCode::InternalServerError);

        let mut res = Response::new(status);
        res.set_body(response.body);

        // Parse content type, defaulting to application/json
        let content_type = if response.content_type == "application/json" {
            tide::http::mime::JSON
        } else {
            tide::http::mime::PLAIN
        };
        res.set_content_type(content_type);
        Ok(res)
    }
}

/// Unified webhook handler for Tide
pub async fn unified_webhook(mut req: Request<AppState>) -> Result<Response> {
    let provider = req.param("provider")?.to_string();
    let body = req.body_bytes().await?;
    let processor = WebhookProcessor::new(req.state().registry.clone());
    let generic_headers = TideHeaderConverter::to_generic_headers(&req);
    let response = processor.process_webhook(&provider, generic_headers, &body);
    TideResponseConverter::from_webhook_response(response)
}

/// Helper function to configure Tide routes
pub fn configure_routes(app: &mut tide::Server<AppState>) {
    app.at("/webhooks/:provider").post(unified_webhook);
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

        fn parse_inbound(
            &self,
            _h: &Headers,
            body: &[u8],
        ) -> std::result::Result<InboundMessage, SmsError> {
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

        fn parse_inbound(
            &self,
            _h: &Headers,
            _b: &[u8],
        ) -> std::result::Result<InboundMessage, SmsError> {
            Err(SmsError::Invalid("cannot parse this".into()))
        }

        fn verify(&self, headers: &Headers, _b: &[u8]) -> std::result::Result<(), SmsError> {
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

    use tide::http::{Method, Request, Response, StatusCode};

    async fn call(provider: &str, token: bool) -> (StatusCode, Option<String>, String) {
        let mut app = tide::with_state(AppState {
            registry: registry(),
        });
        configure_routes(&mut app);
        let mut req = Request::new(
            Method::Post,
            format!("http://localhost/webhooks/{provider}").as_str(),
        );
        req.set_body("hello");
        if token {
            req.insert_header("x-token", "ok");
        }
        let mut resp: Response = app.respond(req).await.unwrap();
        let ct = resp.header("content-type").map(|v| v.last().to_string());
        let body = resp.body_string().await.unwrap();
        (resp.status(), ct, body)
    }

    #[async_std::test]
    async fn known_provider_returns_200_json_with_normalized_message() {
        let (status, ct, body) = call("echo", false).await;
        assert_eq!(status, StatusCode::Ok);
        assert_eq!(ct.as_deref(), Some("application/json"));
        assert!(body.contains("echo-id"), "{body}");
        assert!(body.contains("hello"), "{body}");
    }

    #[async_std::test]
    async fn unknown_provider_returns_404() {
        let (status, _ct, body) = call("nope", false).await;
        assert_eq!(status, StatusCode::NotFound);
        assert!(body.contains("unknown provider"), "{body}");
    }

    #[async_std::test]
    async fn failed_verification_returns_401() {
        let (status, _ct, _b) = call("needs-token", false).await;
        assert_eq!(status, StatusCode::Unauthorized);
    }

    #[async_std::test]
    async fn request_headers_reach_the_provider() {
        // Verification passes, so the provider's parse error (400) is reached.
        let (status, _ct, _b) = call("needs-token", true).await;
        assert_eq!(status, StatusCode::BadRequest);
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
