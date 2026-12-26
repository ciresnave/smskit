//! README claims 4 and 9 with the REAL provider clients and no network beyond
//! 127.0.0.1:
//!
//! * 4: Plivo and Twilio `send` POST to the documented path with Basic auth and
//!   return the provider's message id (a one-shot HTTP server stands in for the API).
//! * 9: the provider names that the README webhook URLs end in (`plivo`,
//!   `twilio`, `aws-sns`) are the registry keys, and each real client answers 200
//!   through `WebhookProcessor` for a payload of its own shape.

use sms_aws_sns::AwsSnsClient;
use sms_core::{Headers, InboundRegistry, SendRequest, SmsClient};
use sms_plivo::PlivoClient;
use sms_twilio::TwilioClient;
use sms_web_generic::WebhookProcessor;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Serve exactly one HTTP request on 127.0.0.1, reply with `status` and `body`,
/// and hand the raw request text back through the join handle.
async fn one_shot_server(
    status: &'static str,
    body: &'static str,
) -> (String, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handle = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = sock.read(&mut chunk).await.unwrap();
            buf.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&buf).to_string();
            if let Some(head_end) = text.find("\r\n\r\n") {
                let len = text[..head_end]
                    .lines()
                    .find_map(|l| {
                        let l = l.to_ascii_lowercase();
                        l.strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                if buf.len() >= head_end + 4 + len {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        sock.write_all(reply.as_bytes()).await.unwrap();
        sock.shutdown().await.ok();
        String::from_utf8_lossy(&buf).to_string()
    });
    (base, handle)
}

fn request() -> SendRequest<'static> {
    SendRequest {
        to: "+14155551234",
        from: "+10005551234",
        text: "hello",
    }
}

#[tokio::test]
async fn plivo_send_posts_json_to_the_message_path_with_basic_auth_and_returns_the_uuid() {
    let (base, server) = one_shot_server(
        "202 Accepted",
        r#"{"message_uuid":["uuid-1"],"api_id":"a"}"#,
    )
    .await;
    let client = PlivoClient::with_base_url("AUTHID", "TOKEN", base);

    let res = client.send(request()).await.unwrap();

    let raw = server.await.unwrap();
    assert!(
        raw.starts_with("POST /v1/Account/AUTHID/Message/ HTTP/1.1"),
        "{raw}"
    );
    assert!(
        raw.contains("authorization: Basic QVVUSElEOlRPS0VO"),
        "{raw}"
    ); // AUTHID:TOKEN
    assert!(
        raw.contains("\"dst\":\"+14155551234\"") && raw.contains("\"src\":\"+10005551234\""),
        "{raw}"
    );
    assert!(raw.contains("\"text\":\"hello\""), "{raw}");
    assert_eq!(res.id, "uuid-1");
    assert_eq!(res.provider, "plivo");
}

#[tokio::test]
async fn plivo_send_reports_a_provider_error_status() {
    let (base, _server) = one_shot_server("401 Unauthorized", r#"{"error":"nope"}"#).await;
    let client = PlivoClient::with_base_url("AUTHID", "TOKEN", base);
    let err = client.send(request()).await.unwrap_err();
    assert!(err.to_string().contains("401"), "{err}");
}

#[tokio::test]
async fn twilio_send_posts_a_form_to_the_messages_path_with_basic_auth_and_returns_the_sid() {
    let (base, server) =
        one_shot_server("201 Created", r#"{"sid":"SM123","status":"queued"}"#).await;
    let client = TwilioClient::new("ACsid", "TOKEN").with_base_url(base);

    let res = client.send(request()).await.unwrap();

    let raw = server.await.unwrap();
    assert!(
        raw.starts_with("POST /2010-04-01/Accounts/ACsid/Messages.json HTTP/1.1"),
        "{raw}"
    );
    assert!(
        raw.contains("authorization: Basic QUNzaWQ6VE9LRU4="),
        "{raw}"
    ); // ACsid:TOKEN
    assert!(raw.contains("application/x-www-form-urlencoded"), "{raw}");
    assert!(
        raw.contains("To=%2B14155551234")
            && raw.contains("From=%2B10005551234")
            && raw.contains("Body=hello"),
        "{raw}"
    );
    assert_eq!(res.id, "SM123");
    assert_eq!(res.provider, "twilio");
}

#[tokio::test]
async fn twilio_send_reports_a_provider_error_status() {
    let (base, _server) = one_shot_server("400 Bad Request", r#"{"message":"bad"}"#).await;
    let client = TwilioClient::new("ACsid", "TOKEN").with_base_url(base);
    let err = client.send(request()).await.unwrap_err();
    assert!(err.to_string().contains("400"), "{err}");
}

#[test]
fn the_three_providers_register_under_the_names_in_the_readme_webhook_urls() {
    let registry = InboundRegistry::new()
        .with(Arc::new(PlivoClient::new("id", "token")))
        .with(Arc::new(
            TwilioClient::new("sid", "token").without_signature_verification(),
        ))
        .with(Arc::new(AwsSnsClient::new("us-east-1", "key", "secret")));

    for name in ["plivo", "twilio", "aws-sns"] {
        assert!(
            registry.get(name).is_some(),
            "no provider registered as {name}"
        );
    }
    assert!(registry.get("sns").is_none());
}

#[test]
fn each_real_provider_answers_200_through_the_processor_for_its_own_payload() {
    let registry = InboundRegistry::new()
        .with(Arc::new(PlivoClient::new("id", "token")))
        .with(Arc::new(
            TwilioClient::new("sid", "token").without_signature_verification(),
        ))
        .with(Arc::new(AwsSnsClient::new("us-east-1", "key", "secret")));
    let processor = WebhookProcessor::new(registry);
    let none: Headers = vec![];

    let form = b"From=%2B14155551234&To=%2B10005551234&Text=hi&MessageUUID=u1";
    let r = processor.process_webhook("plivo", none.clone(), form);
    assert_eq!(r.status.as_u16(), 200, "{}", r.body);
    assert!(r.body.contains("\"provider\":\"plivo\""), "{}", r.body);

    let form = b"From=%2B14155551234&To=%2B10005551234&Body=hi&MessageSid=SM1";
    let r = processor.process_webhook("twilio", none.clone(), form);
    assert_eq!(r.status.as_u16(), 200, "{}", r.body);
    assert!(r.body.contains("\"provider\":\"twilio\""), "{}", r.body);

    let sns = r#"{"Type":"SubscriptionConfirmation","MessageId":"m1","TopicArn":"arn:aws:sns:us-east-1:1:t","Message":"confirm","Timestamp":"2026-12-26T00:00:00.000Z","SubscribeURL":"https://example.invalid/confirm","SignatureVersion":"1","Signature":"sig","SigningCertURL":"https://example.invalid/cert.pem"}"#;
    let r = processor.process_webhook("aws-sns", none, sns.as_bytes());
    assert_eq!(r.status.as_u16(), 200, "{}", r.body);
    assert!(r.body.contains("\"provider\":\"aws-sns\""), "{}", r.body);
}

#[test]
fn the_normalized_reply_carries_the_provider_timestamp_as_the_time_crate_serializes_it() {
    // README shows `"timestamp": [2024, 365, 12, 34, 56, 0, 0, 0, 0]` in the normalized reply:
    // year, ordinal day, hour, minute, second, nanosecond, offset hours, minutes, seconds.
    let registry = InboundRegistry::new().with(Arc::new(PlivoClient::new("id", "token")));
    let processor = WebhookProcessor::new(registry);
    let form = b"From=%2B14155551234&To=%2B10005551234&Text=hi&Time=2024-12-30T12%3A34%3A56Z";

    let r = processor.process_webhook("plivo", vec![], form);

    assert_eq!(r.status.as_u16(), 200, "{}", r.body);
    let json: serde_json::Value = serde_json::from_str(&r.body).unwrap();
    assert_eq!(
        json["timestamp"],
        serde_json::json!([2024, 365, 12, 34, 56, 0, 0, 0, 0]),
        "{}",
        r.body
    );
}

#[test]
fn the_readme_aws_sns_constructor_and_twilio_webhook_url_builder_compile_as_written() {
    let _sns = AwsSnsClient::new("us-east-1", "AKIAEXAMPLE", "secret");
    let twilio =
        TwilioClient::new("AC1", "tok").with_webhook_url("https://example.test/webhooks/twilio");
    assert_eq!(
        twilio.webhook_url.as_deref(),
        Some("https://example.test/webhooks/twilio")
    );
}
