# Interaction History

This file records every user prompt and corresponding assistant summary in sequential order. It is tracked in Git and excluded from `crates.io` releases via `exclude = ["docs/history/**"]` in `Cargo.toml`.

---

## 1. Architecture & Design Alignment (`/grill-me`)

- **Date:** 2026-12-02
- **User Request:** Provided the Master Prompt for `usps-v3-sdk` and invoked `/grill-me` to align on every design decision before implementation.
- **Decisions Locked:**
  - **Crate & Toolchain:** `usps-v3-sdk` v0.1.0, Rust Edition 2024, MSRV 1.85, repository `https://github.com/cesarvergarab/usps-v3-sdk`, `MIT OR Apache-2.0` license.
  - **Git Workflow:** Commit Phase 0 on `main`, then use feature/docs branches per phase with Conventional Commits.
  - **HTTP & TLS:** Async-only (`tokio` + `reqwest`), `rustls-tls` default feature, optional `native-tls` feature.
  - **Time & Secrets:** `time` crate (`formatting`, `parsing`, `serde`); `secrecy` crate (`SecretString` with zeroize-on-drop and redacted `Debug`).
  - **Resilience & Testing:** Custom retry/backoff layer in transport (OAuth2 401 refresh, `429 Retry-After`, exponential backoff with jitter for idempotent `5xx` only); `wiremock` for mocked HTTP tests.
  - **Spec Verification:** Fetch and verify official USPS v3 OpenAPI specifications from `developer.usps.com` / USPS GitHub and cache reference notes in `docs/`.
- **Outcome:** Presented the locked design summary and awaited explicit go-ahead before writing files.

## 2. Phase 0: Project Initialization & Governance Setup

- **Date:** 2026-12-02
- **User Request:** `go` — execute Phase 0.
- **Actions Taken:**
  - Initialized Git repository on `main` and created `Cargo.toml` with full `crates.io` metadata, `exclude = ["docs/history/**"]`, strict `[lints.rust]` / `[lints.clippy]`, and `clippy.toml`.
  - Added `LICENSE-MIT` and `LICENSE-APACHE` attributed to `César A Vergara Buenaventura <cesarvergarab@gmail.com>`.
  - Created `src/lib.rs` with `#![deny(missing_docs)]` and initial unit test, plus `README.md` and `.gitignore`.
  - Created `docs/TECHNICAL_MANUAL.md`, `docs/history/HISTORY.md`, and `.github/workflows/ci.yml`.
  - Ran `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all-features`, and `cargo doc --no-deps --all-features`.

## 3. Phase 1: Core Client, Auth & Error Foundation

- **Date:** 2026-12-02
- **User Request:** `go until the final Phase` — executing Phase 1 on branch `feat/core-client-auth`.
- **Actions Taken:**
  - Verified official USPS v3 base URLs (`https://apis.usps.com`, `https://apis-tem.usps.com`), `/oauth2/v3/token` JSON client-credentials flow, and USPS v3 JSON error envelope schemas.
  - Implemented `src/config.rs` (`Environment`, `RetryConfig`, `ClientConfig`), `src/error.rs` (`UspsError`, `ApiError`, `ApiErrorDetail`, OAuth2 & API error parsers), `src/auth.rs` (single-flight `TokenProvider` with `secrecy::SecretString` and 60s expiry skew), `src/transport.rs` (`Transport` with `401` single-refresh replay, `429 Retry-After`, and idempotency-gated exponential backoff with jitter), and `src/client.rs` (`UspsClient`, `UspsClientBuilder`).
  - Added `wiremock` unit tests covering OAuth2 caching/invalidation, idempotent `GET` retries vs non-idempotent `POST` non-retry, error parsing, and builder validation.
  - Updated `docs/TECHNICAL_MANUAL.md` and `docs/history/HISTORY.md`.

## 4. Phase 2: Read-Only & Lookup APIs

- **Date:** 2026-12-02
- **User Request:** `go until the final Phase` — executing Phase 2 on branch `feat/lookup-apis`.
- **Actions Taken:**
  - Verified USPS v3 endpoints for Addresses (`/addresses/v3/address`, `/addresses/v3/city-state`, `/addresses/v3/zipcode`), Locations (`/locations/v3/dropoff-locations`, `/locations/v3/post-office-locations`), and Domestic/International Prices (`/prices/v3/{base-rates,total-rates}/search`, `/international-prices/v3/{base-rates,total-rates}/search`).
  - Implemented `src/addresses.rs`, `src/locations.rs`, and `src/prices.rs` with input validation, `time::Date` ISO-8601 serialization, and `wiremock` unit tests.
  - Exposed `.addresses()`, `.locations()`, and `.prices()` handles on `UspsClient`.
  - Removed Phase 1 temporary `#[allow(dead_code)]` annotations in `transport.rs` and `error.rs`.
  - Updated `docs/TECHNICAL_MANUAL.md` and `docs/history/HISTORY.md`.

## 5. Phase 3: Tracking & Operational APIs

- **Date:** 2026-12-02
- **User Request:** `go until the final Phase` — executing Phase 3 on branch `feat/tracking-pickup-scanforms`.
- **Actions Taken:**
  - Verified USPS v3 endpoints for Tracking (`/tracking/v3/tracking/{trackingNumber}`, `/notifications`, `/proof-of-delivery`), Carrier Pickup (`/pickup/v3/carrier-pickup/eligibility`, `/carrier-pickup`, `/carrier-pickup/{confirmationNumber}`), and SCAN Forms (`/scan-forms/v3/scan-form`).
  - Extracted shared ISO-8601 date serde helpers into `src/serde_helpers.rs` (`iso_date`, `opt_iso_date`).
  - Implemented `src/tracking.rs`, `src/pickup.rs`, and `src/scan_forms.rs` with `#[non_exhaustive]` enums (`TrackingExpand`, `LetterType`), input validation, and `wiremock` tests.
  - Exposed `.tracking()`, `.pickup()`, and `.scan_forms()` handles on `UspsClient`.
  - Updated `docs/TECHNICAL_MANUAL.md` and `docs/history/HISTORY.md`.

## 6. Phase 4: Transactional Labels & Binary Payloads

- **Date:** 2026-12-02
- **User Request:** `go until the final Phase` — executing Phase 4 on branch `feat/labels-binary-payloads`.
- **Actions Taken:**
  - Verified USPS v3 Payments (`/payments/v3/payment-authorization`) and Domestic/International Labels (`/labels/v3/label`, `/international-labels/v3/international-label`, `DELETE` cancellation) endpoints and `X-Payment-Authorization-Token` header flow.
  - Implemented `src/payments.rs` (`PaymentAuthorizationRequest`, `PaymentRole`, redacted `PaymentAuthorizationResponse` with `SecretString`).
  - Implemented `src/labels.rs` (`LabelsClient`, `DomesticLabelRequest`, `InternationalLabelRequest`, `CustomsForm`, `LabelImageType`, `RawLabelResponse` with `multipart/mixed` parser and base64 image decoder).
  - Extended `Transport` with `execute_with_content_type` to preserve `Content-Type` headers for binary/multipart responses.
  - Updated `docs/TECHNICAL_MANUAL.md` and `docs/history/HISTORY.md`.

## 7. Phase 5: Hardening, Examples & Final 100% Coverage Audit

- **Date:** 2026-12-02
- **User Request:** `go until the final Phase` — executing Phase 5 on branch `docs/examples-and-coverage-audit`.
- **Actions Taken:**
  - Added runnable examples `examples/address_and_rates.rs` and `examples/label_workflow.rs`.
  - Verified `cargo package --list` excludes `docs/history/**`.
  - Audited implemented SDK against the live USPS v3 Developer Portal catalog (`developer.usps.com` / `USPS/api-examples`).
  - Documented the complete Coverage Matrix, API improvement recommendations, and Phases 6–8 Extension Plan in `docs/TECHNICAL_MANUAL.md`.
  - Ran full verification gate (`fmt`, `clippy`, `test`, `doc`).

## 8. Phase 6 & Publication Readiness Review

- **Date:** 2026-12-02
- **User Request:** Implement Phase 6, review documentation for `crates.io` and GitHub standards using `https://github.com/Cesarius1970/USPS-V3-SDK.git`, and perform final commit.
- **Actions Taken:**
  - Verified live USPS v3 endpoints for Service Standards (`/service-standards-directory/v3/*`, `/international-service-standards/v3/estimates`, `/service-standards-files/v3/*`), Shipping Options (`/shipments/v3/options/search`), and UserInfo (`/oauth2-oidc/v3/userinfo`).
  - Implemented `src/standards.rs`, `src/shipping_options.rs`, and `src/user_info.rs`, wired `.standards()`, `.shipping_options()`, and `.user_info()` onto `UspsClient`, and added `wiremock` tests.
  - Updated `Cargo.toml` (`repository`, `homepage`, `documentation` pointing to `Cesarius1970/USPS-V3-SDK` and `docs.rs/usps-v3-sdk`), refreshed `README.md` with badges, MSRV, feature table, and Quick Start, added `CHANGELOG.md`, and updated `docs/TECHNICAL_MANUAL.md`.
  - Configured git remote `origin` to `https://github.com/Cesarius1970/USPS-V3-SDK.git` and ran the full verification gate + `cargo publish --dry-run`.
