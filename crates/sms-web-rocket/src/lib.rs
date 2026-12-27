//! # SMS Web Rocket
//!
//! [Rocket](https://rocket.rs/) web framework integration for smskit webhook
//! processing.

use rocket::{Request, State, http::Status};
use sms_core::{Headers, InboundRegistry};
use sms_web_generic::{ResponseConverter, WebhookProcessor};

/// Shared application state holding the provider registry.
#[derive(Clone)]
pub struct AppState {
    pub registry: InboundRegistry,
}

/// Raw body data extractor for Rocket.
#[derive(Debug)]
pub struct RawBody(pub Vec<u8>);

#[rocket::async_trait]
impl<'r> rocket::data::FromData<'r> for RawBody {
    type Error = Box<dyn std::error::Error + Send + Sync>;

    async fn from_data(
        _req: &'r Request<'_>,
        data: rocket::Data<'r>,
    ) -> rocket::data::Outcome<'r, Self> {
        use rocket::data::ToByteUnit;

        match data.open(2.megabytes()).into_bytes().await {
            Ok(bytes) if bytes.is_complete() => {
                rocket::data::Outcome::Success(RawBody(bytes.into_inner()))
            }
            Ok(_) => rocket::data::Outcome::Error((
                Status::PayloadTooLarge,
                Box::new(std::io::Error::other("Body too large")),
            )),
            Err(e) => rocket::data::Outcome::Error((Status::BadRequest, Box::new(e))),
        }
    }
}

/// Request guard that extracts HTTP headers into smskit's generic
/// [`Headers`](sms_core::Headers) format.
pub struct ExtractedHeaders(pub Headers);

#[rocket::async_trait]
impl<'r> rocket::request::FromRequest<'r> for ExtractedHeaders {
    type Error = std::convert::Infallible;

    async fn from_request(req: &'r Request<'_>) -> rocket::request::Outcome<Self, Self::Error> {
        let headers: Headers = req
            .headers()
            .iter()
            .map(|h| (h.name().to_string(), h.value().to_string()))
            .collect();
        rocket::request::Outcome::Success(ExtractedHeaders(headers))
    }
}

/// Rocket-specific response converter.
pub struct RocketResponseConverter;

impl ResponseConverter for RocketResponseConverter {
    type ResponseType = (Status, (rocket::http::ContentType, String));

    fn from_webhook_response(response: sms_core::WebhookResponse) -> Self::ResponseType {
        let status = match response.status.as_u16() {
            200 => Status::Ok,
            400 => Status::BadRequest,
            401 => Status::Unauthorized,
            404 => Status::NotFound,
            _ => Status::InternalServerError,
        };

        let content_type = match response.content_type.as_str() {
            "application/json" => rocket::http::ContentType::JSON,
            _ => rocket::http::ContentType::Plain,
        };

        (status, (content_type, response.body))
    }
}

/// Unified webhook handler for Rocket.
///
/// Extracts the provider name from the URL path, reads headers via a request
/// guard, and delegates to the [`WebhookProcessor`].
#[rocket::post("/webhooks/<provider>", data = "<body>")]
pub fn unified_webhook(
    provider: String,
    body: RawBody,
    extracted: ExtractedHeaders,
    state: &State<AppState>,
) -> (Status, (rocket::http::ContentType, String)) {
    let processor = WebhookProcessor::new(state.registry.clone());
    let response = processor.process_webhook(&provider, extracted.0, &body.0);
    RocketResponseConverter::from_webhook_response(response)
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

    use rocket::http::{ContentType, Header, Status};
    use rocket::local::blocking::Client;

    fn client() -> Client {
        let rocket = rocket::build()
            .manage(AppState {
                registry: registry(),
            })
            .mount("/", rocket::routes![unified_webhook]);
        Client::tracked(rocket).unwrap()
    }

    #[test]
    fn known_provider_returns_200_json_with_normalized_message() {
        let client = client();
        let resp = client.post("/webhooks/echo").body("hello").dispatch();
        assert_eq!(resp.status(), Status::Ok);
        assert_eq!(resp.content_type(), Some(ContentType::JSON));
        let body = resp.into_string().unwrap();
        assert!(body.contains("echo-id"), "{body}");
        assert!(body.contains("hello"), "{body}");
    }

    #[test]
    fn unknown_provider_returns_404() {
        let client = client();
        let resp = client.post("/webhooks/nope").body("x").dispatch();
        assert_eq!(resp.status(), Status::NotFound);
        let body = resp.into_string().unwrap();
        assert!(body.contains("unknown provider"), "{body}");
    }

    #[test]
    fn failed_verification_returns_401() {
        let client = client();
        let resp = client.post("/webhooks/needs-token").body("x").dispatch();
        assert_eq!(resp.status(), Status::Unauthorized);
    }

    #[test]
    fn request_headers_reach_the_provider() {
        let client = client();
        let resp = client
            .post("/webhooks/needs-token")
            .header(Header::new("x-token", "ok"))
            .body("x")
            .dispatch();
        // Verification passes, so the provider's parse error (400) is reached.
        assert_eq!(resp.status(), Status::BadRequest);
    }

    #[test]
    fn response_converter_maps_status_codes() {
        let resp = sms_core::WebhookResponse {
            status: sms_core::HttpStatus::Ok,
            body: "{}".into(),
            content_type: "application/json".into(),
        };
        let (status, (ct, body)) = RocketResponseConverter::from_webhook_response(resp);
        assert_eq!(status, Status::Ok);
        assert_eq!(ct, ContentType::JSON);
        assert_eq!(body, "{}");
    }
}

/// Compiles and runs the code blocks of the crate README as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
