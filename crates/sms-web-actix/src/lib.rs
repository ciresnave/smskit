//! Actix-web integration for smskit: [`configure_routes`] registers `POST /webhooks/{provider}` and runs each request through the generic webhook processor.

use actix_web::{HttpRequest, HttpResponse, Result, web};
use bytes::Bytes;
use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{HeaderConverter, ResponseConverter, WebhookProcessor};

#[derive(Clone)]
pub struct AppData {
    pub registry: InboundRegistry,
}

/// Actix-web-specific header converter
pub struct ActixHeaderConverter;

impl HeaderConverter for ActixHeaderConverter {
    type HeaderType = HttpRequest;

    fn to_generic_headers(req: &Self::HeaderType) -> Headers {
        req.headers()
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

/// Actix-web-specific response converter
pub struct ActixResponseConverter;

impl ResponseConverter for ActixResponseConverter {
    type ResponseType = HttpResponse;

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let mut builder = HttpResponse::build(
            actix_web::http::StatusCode::from_u16(response.status.as_u16())
                .unwrap_or(actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
        );

        builder
            .content_type(response.content_type.as_str())
            .body(response.body)
    }
}

/// Unified webhook handler for Actix-web
pub async fn unified_webhook(
    path: web::Path<String>,
    req: HttpRequest,
    body: Bytes,
    data: web::Data<AppData>,
) -> Result<HttpResponse> {
    let provider = path.into_inner();
    let processor = WebhookProcessor::new(data.registry.clone());
    let generic_headers = ActixHeaderConverter::to_generic_headers(&req);
    let response = processor.process_webhook(&provider, generic_headers, &body);
    Ok(ActixResponseConverter::from_webhook_response(response))
}

/// Helper function to configure Actix routes
pub fn configure_routes(cfg: &mut web::ServiceConfig) {
    cfg.route("/webhooks/{provider}", web::post().to(unified_webhook));
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, test};
    use sms_core::{InboundMessage, InboundWebhook, SmsError};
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

    fn app_data() -> web::Data<AppData> {
        let registry = InboundRegistry::new()
            .with(Arc::new(Echo))
            .with(Arc::new(NeedsToken));
        web::Data::new(AppData { registry })
    }

    #[actix_web::test]
    async fn known_provider_returns_200_with_normalized_message() {
        let app =
            test::init_service(App::new().app_data(app_data()).configure(configure_routes)).await;
        let req = test::TestRequest::post()
            .uri("/webhooks/echo")
            .set_payload("hello")
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status().as_u16(), 200);
        assert_eq!(
            resp.headers().get("content-type").unwrap(),
            "application/json"
        );
        let body = String::from_utf8(test::read_body(resp).await.to_vec()).unwrap();
        assert!(body.contains("echo-id"), "{body}");
        assert!(body.contains("hello"), "{body}");
    }

    #[actix_web::test]
    async fn unknown_provider_returns_404() {
        let app =
            test::init_service(App::new().app_data(app_data()).configure(configure_routes)).await;
        let req = test::TestRequest::post()
            .uri("/webhooks/nope")
            .set_payload("x")
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status().as_u16(), 404);
        // A missing route is also 404; the body proves the handler ran.
        let body = String::from_utf8(test::read_body(resp).await.to_vec()).unwrap();
        assert!(body.contains("unknown provider"), "{body}");
    }

    #[actix_web::test]
    async fn failed_verification_returns_401() {
        let app =
            test::init_service(App::new().app_data(app_data()).configure(configure_routes)).await;
        let req = test::TestRequest::post()
            .uri("/webhooks/needs-token")
            .set_payload("x")
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status().as_u16(), 401);
    }

    #[actix_web::test]
    async fn request_headers_reach_the_provider() {
        let app =
            test::init_service(App::new().app_data(app_data()).configure(configure_routes)).await;
        let req = test::TestRequest::post()
            .uri("/webhooks/needs-token")
            .insert_header(("x-token", "ok"))
            .set_payload("x")
            .to_request();
        // Verification now passes, so the provider's parse error (400) is reached.
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status().as_u16(), 400);
    }

    #[actix_web::test]
    async fn get_is_not_routed() {
        let app =
            test::init_service(App::new().app_data(app_data()).configure(configure_routes)).await;
        let req = test::TestRequest::get().uri("/webhooks/echo").to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status().as_u16(), 405);
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
