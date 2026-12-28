# sms-aws-sns

[Amazon SNS](https://aws.amazon.com/sns/) backend for [smskit](https://github.com/ciresnave/smskit): `AwsSnsClient` sends SMS through SNS and parses SNS notifications posted to a webhook.

```toml
[dependencies]
sms-aws-sns = "0.6"
sms-core = "0.6"
```

`AwsSnsClient::new(region, access_key_id, secret_access_key)` takes explicit credentials. `AwsSnsClient::from_env()` reads `AWS_REGION` (or `AWS_DEFAULT_REGION`), `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`. `AwsSnsClient::with_default_credentials(region)` uses the standard AWS credential chain.

`parse_inbound` turns an SNS `SubscriptionConfirmation` post into an `InboundMessage` whose text says confirmation is required:

```rust
use sms_aws_sns::AwsSnsClient;
use sms_core::InboundWebhook;

let client = AwsSnsClient::new("us-east-1", "key", "secret");
let body = br#"{"Type":"SubscriptionConfirmation","MessageId":"m1","TopicArn":"arn:aws:sns:us-east-1:123456789012:t","Message":"confirm","Timestamp":"2026-01-01T00:00:00Z","SignatureVersion":"1","Signature":"s","SigningCertURL":"https://example.com/cert.pem"}"#;
let message = client.parse_inbound(&vec![], body).unwrap();
assert_eq!(message.text, "Subscription confirmation required");
assert_eq!(message.provider, "aws-sns");
assert!(client.verify(&vec![], b"unsigned").is_ok());
```

smskit does not verify SNS message signatures: `verify` accepts every request. verify them yourself before trusting a payload. See the [repository README](https://github.com/ciresnave/smskit) for sending and webhook examples.

MIT OR Apache-2.0
