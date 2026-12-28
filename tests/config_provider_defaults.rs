//! A provider section that leaves `verify_signatures` out reads as `true`.

use smskit::config::{PlivoConfig, TwilioConfig};

#[test]
fn provider_sections_default_to_verifying_signatures() {
    let plivo: PlivoConfig = serde_json::from_str(r#"{"auth_id":"a","auth_token":"b"}"#).unwrap();
    assert!(plivo.verify_signatures);
    let twilio: TwilioConfig =
        serde_json::from_str(r#"{"account_sid":"a","auth_token":"b"}"#).unwrap();
    assert!(twilio.verify_signatures);
}
