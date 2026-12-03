# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added
- Core `UspsClient`, `UspsClientBuilder`, `Environment` (`Production`, `Sandbox`, `Custom`), and `RetryConfig`.
- Thread-safe OAuth 2.0 `client_credentials` `TokenProvider` with single-flight refresh and `secrecy` redaction.
- Structured `UspsError` hierarchy (`thiserror`) parsing USPS v3 resource and OAuth2 error payloads.
- Idempotency-aware HTTP transport with `401` token refresh, `429 Retry-After`, and exponential backoff with jitter.
- **Addresses v3:** `validate_address`, `city_state`, `zip_code`.
- **Locations v3:** `dropoff_locations`, `post_office_locations`.
- **Prices v3:** Domestic and International `base_rates` and `total_rates`.
- **Tracking v3:** `get` (`Summary` / `Detail`), `subscribe_notifications`, `proof_of_delivery`.
- **Carrier Pickup v3:** `check_eligibility`, `schedule`, `update`, `cancel`.
- **SCAN Forms v3:** `create` (PS Form 5630).
- **Payments & Labels v3:** `payments().authorize`, Domestic & International `create` / `create_raw` / `cancel`, base64 decoding, and `multipart/mixed` parsing.
- **Service Standards v3:** `zip5_codes`, `domestic_estimates`, `international_estimates`, `list_files`, `generate_signed_url`.
- **Shipping Options v3:** `search` (`/shipments/v3/options/search`).
- **UserInfo 3.0:** `get` (`/oauth2-oidc/v3/userinfo`).
- Runnable examples (`examples/address_and_rates.rs`, `examples/label_workflow.rs`), `docs/TECHNICAL_MANUAL.md`, and GitHub Actions CI.
