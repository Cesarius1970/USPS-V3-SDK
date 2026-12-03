# usps-v3-sdk

[![CI](https://github.com/Cesarius1970/USPS-V3-SDK/actions/workflows/ci.yml/badge.svg)](https://github.com/Cesarius1970/USPS-V3-SDK/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/usps-v3-sdk.svg)](https://crates.io/crates/usps-v3-sdk)
[![Docs.rs](https://docs.rs/usps-v3-sdk/badge.svg)](https://docs.rs/usps-v3-sdk)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

Strongly-typed, async Rust SDK for the USPS v3 REST API ecosystem.

## Installation

```toml
[dependencies]
usps-v3-sdk = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

**MSRV:** Rust `1.85` (Edition 2024).

### Feature Flags

| Feature | Default | Description |
|---------|---------|-------------|
| `rustls-tls` | Yes | Uses `rustls` via `reqwest/rustls-tls` |
| `native-tls` | No | Uses platform TLS via `reqwest/native-tls` |

## Quick Start

```rust,no_run
use usps_v3_sdk::addresses::AddressRequest;
use usps_v3_sdk::{Environment, UspsClient};

#[tokio::main]
async fn main() -> usps_v3_sdk::Result<()> {
    let client = UspsClient::builder("CLIENT_ID", "CLIENT_SECRET")
        .environment(Environment::Sandbox)
        .build()?;

    let validated = client
        .addresses()
        .validate_address(&AddressRequest::new("1600 Pennsylvania Ave NW").zip_code("20500"))
        .await?;

    println!("{:?}", validated.address);
    Ok(())
}
```

See runnable examples in [`examples/`](examples/) and the full architecture & API coverage matrix in [`docs/TECHNICAL_MANUAL.md`](docs/TECHNICAL_MANUAL.md).

## Supported USPS v3 APIs

- **Authentication:** OAuth 2.0 `client_credentials` (`/oauth2/v3/token`) with thread-safe caching & automatic refresh
- **UserInfo:** Granted `CRID` / `MID` / OIDC claims (`/oauth2-oidc/v3/userinfo`)
- **Addresses:** Standardization, city/state lookup, ZIP Code lookup (`/addresses/v3/*`)
- **Locations:** Commercial drop-off facilities & retail Post Offices (`/locations/v3/*`)
- **Prices:** Domestic & International base/total rates (`/prices/v3/*`, `/international-prices/v3/*`)
- **Service Standards:** Domestic directory, international estimates, bulk file signed URLs (`/service-standards-directory/v3/*`, `/international-service-standards/v3/*`, `/service-standards-files/v3/*`)
- **Shipping Options:** Combined pricing and delivery standards (`/shipments/v3/options/search`)
- **Tracking:** Status/events, email notifications, Proof of Delivery (`/tracking/v3/*`)
- **Carrier Pickup:** Eligibility, schedule, update, cancel (`/pickup/v3/*`)
- **SCAN Forms:** PS Form 5630 generation (`/scan-forms/v3/scan-form`)
- **Payments & Labels:** Payment authorization tokens (`/payments/v3/payment-authorization`), Domestic & International labels, cancellation, base64/binary/multipart payloads (`/labels/v3/*`, `/international-labels/v3/*`)

## Safety & Resilience

- `#![deny(missing_docs)]` and `unsafe_code = "forbid"`
- Zero `.unwrap()`, `.expect()`, or `panic!` in library code
- `secrecy::SecretString` redaction and zeroize-on-drop for OAuth2 secrets, bearer tokens, and payment tokens
- Idempotency-aware retries (`GET`/`PUT`/`DELETE` only) with `401` single-refresh replay, `429 Retry-After`, and exponential backoff with jitter

## License

Dual-licensed under either:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option.

Copyright (c) 2026 César A Vergara Buenaventura <cesarvergarab@gmail.com>
