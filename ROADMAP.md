# Roadmap

## Next

- **Move smskit to HTTPAnt.** smskit does its HTTP through HTTPAnt ([`httpant`](https://crates.io/crates/httpant)): the provider clients' outgoing requests and the webhook adapters. The first step is a survey of which parts HTTPAnt covers and which dependencies each one replaces.
