# `usps-v3-sdk` Technical Manual

## 1. Overview

`usps-v3-sdk` is an async-only, strongly-typed Rust SDK for the USPS v3 REST API ecosystem. It is designed around strict compile-time safety, zero panics in library code, redacted credential handling, and idempotency-aware HTTP resilience.

## 2. Architecture

```mermaid
flowchart LR
    User["Caller / Application"] --> Client["UspsClient"]
    Client --> Modules["API Modules (Addresses, Locations, Prices, Tracking, Pickup, ScanForms, Labels)"]
    Modules --> Transport["HTTP Transport & Retry Layer"]
    Transport --> Auth["OAuth2 TokenProvider (client_credentials)"]
    Transport --> Http["reqwest (rustls-tls / native-tls)"]
    Http --> Usps["USPS v3 REST APIs"]
```

### Implemented & Planned Module Responsibilities

| Module | Responsibility | Status |
|--------|---------------|--------|
| `config` | `Environment` (`Production`, `Sandbox`, `Custom`), `ClientConfig`, `RetryConfig` | Implemented (Phase 1) |
| `error` | Strongly-typed `UspsError` hierarchy (`thiserror`), `ApiError`, OAuth2 & USPS error parsing | Implemented (Phase 1) |
| `auth` | Thread-safe OAuth 2.0 `client_credentials` token cache and single-flight refresh | Implemented (Phase 1) |
| `transport` | `reqwest` wrapper, `401` refresh, `429 Retry-After`, idempotent `5xx` backoff + jitter | Implemented (Phase 1) |
| `client` | `UspsClient` and fluent `UspsClientBuilder` | Implemented (Phase 1) |
| `addresses` | Address validation, city/state lookup, ZIP code lookup | Implemented (Phase 2) |
| `locations` | Post Office / drop-off locations search | Implemented (Phase 2) |
| `prices` | Domestic & International price lookups | Implemented (Phase 2) |
| `tracking` | Package tracking, proof, and notifications | Implemented (Phase 3) |
| `pickup` | Package pickup availability, scheduling, updates, cancellation | Implemented (Phase 3) |
| `scan_forms` | SCAN form generation | Implemented (Phase 3) |
| `payments` | Payment authorization tokens (`X-Payment-Authorization-Token`) | Implemented (Phase 4) |
| `labels` | Domestic/International labels, cancellation, binary/PDF/ZPL & multipart payloads | Implemented (Phase 4) |
| `standards` | Service Standards Directory, International Standards, Standards Files | Implemented (Phase 6) |
| `shipping_options` | Unified pricing + service standards search (`/shipments/v3/options/search`) | Implemented (Phase 6) |
| `user_info` | OIDC UserInfo 3.0 claims (`CRID`s, `MID`s, account claims) | Implemented (Phase 6) |

## 3. Authentication Flow (Design)

- Uses OAuth 2.0 `client_credentials` grant against USPS v3 token endpoint.
- Credentials (`client_secret`, bearer tokens, payment authorization tokens) are stored in `secrecy::SecretString` so they zeroize on drop and render as `[REDACTED]` in `Debug`.
- Token caching uses `tokio::sync::RwLock` / single-flight refresh coordination to prevent thundering-herd token refreshes under concurrent requests.

## 4. Error Hierarchy (Design)

- All public fallible functions return `Result<T, UspsError>`.
- No `.unwrap()`, `.expect()`, or `panic!` in library code (enforced via `[lints.clippy]` in `Cargo.toml`).
- Structured API errors capture HTTP status code, USPS error code/message/detail fields, and rate-limit metadata (`Retry-After`).

## 5. Retry & Rate-Limit Mechanics (Design)

- **Idempotency:** Only idempotent HTTP methods (`GET`, `PUT`, `DELETE`) are retried automatically on transient `5xx` or transport failures. Non-idempotent `POST` requests are never blindly retried.
- **Rate Limits (`429`):** Honors `Retry-After` header with configurable bounds.
- **Backoff:** Exponential backoff with jitter for transient errors.
- **Auth (`401`):** Triggers a single token refresh and replays the request once.

## 6. Verification Gate

Every phase must pass:
```bash
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features
cargo doc --no-deps --all-features
```

---

## 7. Final 100% USPS v3 API Coverage Audit (Phase 5)

**Audit Date:** 2026-12-02  
**Reference Source:** USPS Developer Portal (`developer.usps.com`) and `USPS/api-examples` v3 catalog.  
**Verdict:** **Partial Coverage (~55% of total USPS v3 API families; 100% of core shipping/lookup/label MVP scope).**

### 7.1 Coverage Matrix

| USPS v3 API Family | SDK Module | Status | Notes |
|--------------------|------------|--------|-------|
| OAuth 2.0 (`/oauth2/v3/token`) | `auth` | Covered | `client_credentials`, caching, single-flight refresh, `401` replay |
| Addresses 3.0 (`/addresses/v3/*`) | `addresses` | Covered | `address`, `city-state`, `zipcode` |
| Locations 3.0 (`/locations/v3/*`) | `locations` | Partial | `dropoff-locations`, `post-office-locations`; missing collection boxes / kiosks |
| Domestic Prices 3.0 (`/prices/v3/*`) | `prices` | Partial | `base-rates/search`, `total-rates/search`; missing `base-rates-list/search`, `extra-service-rates/search` |
| International Prices 3.0 (`/international-prices/v3/*`) | `prices` | Partial | `base-rates/search`, `total-rates/search`; missing list/extra-service variants |
| Tracking 3.0 (`/tracking/v3/*`) | `tracking` | Partial | `tracking/{num}`, `notifications`, `proof-of-delivery`; `v3r2` migration path pending |
| Carrier Pickup 3.0 (`/pickup/v3/*`) | `pickup` | Covered | `eligibility`, `schedule`, `update`, `cancel` |
| SCAN Forms 3.0 (`/scan-forms/v3/*`) | `scan_forms` | Covered | `POST /scan-forms/v3/scan-form` |
| Payments 3.0 (`/payments/v3/*`) | `payments` | Covered | `POST /payments/v3/payment-authorization` |
| Domestic Labels 3.0 (`/labels/v3/*`) | `labels` | Partial | `label` (`POST`/`DELETE`), raw/multipart; missing return labels & manifest endpoints |
| International Labels 3.0 (`/international-labels/v3/*`) | `labels` | Covered | `international-label` (`POST`/`DELETE`), raw/multipart |
| UserInfo 3.0 (`/oauth2-oidc/v3/userinfo`) | `user_info` | Covered | User-granted CRID, MID, and OIDC claims |
| Shipping Options 3.0 (`/shipments/v3/options/*`) | `shipping_options` | Covered | Unified pricing + service standards search |
| Service Standards 3.0 & International & Files | `standards` | Covered | `zip5Codes`, `reporter`, `estimates`, `files`, `generate-signed-url` |
| NCOA 3.0 | — | Missing | National Change of Address list cleansing |
| Containers 3.0 | — | Missing | Intelligent Mail Container barcodes (`IMcb`) |
| Subscriptions 3.0 / 4.0 (Webhooks) | — | Missing | Tracking, Addresses, Adjustments, Disputes webhook management |
| Adjustments 3.0 | — | Missing | Automated Package Verification (APV) postage discrepancy lookups |
| Appointments 3.0 (FAST) | — | Missing | Drop-ship appointment scheduling |

### 7.2 Improvements for Currently Covered APIs

1. **Typed Domain Enums:** Replace free-form `String` fields (`mail_class`, `processing_category`, `rate_indicator`, `account_type`) with `#[non_exhaustive]` enums + `Other(String)` fallback so compile-time safety improves without breaking on new USPS codes.
2. **Pagination Stream Helper:** Add an async pagination helper (e.g. `futures::Stream` or cursor iterator) for `locations::post_office_locations` (`limit` / `offset`).
3. **Payment Token Caching:** Add an optional `PaymentTokenProvider` wrapper (similar to `TokenProvider`) to cache and auto-refresh `X-Payment-Authorization-Token` across high-throughput label batches.
4. **Tracking v3.2 (`v3r2`) Support:** Add configurable version path or `v3r2` client methods ahead of the USPS July 31, 2027 Tracking v3.0 retirement.
5. **Typed Timestamps:** Parse `TrackingEvent::event_timestamp` into `time::OffsetDateTime` with raw string fallback.

### 7.3 Step-by-Step Extension Plan (Phases 6–8)

- **Phase 6 — Standards, Shipping Options & UserInfo:**
  1. Implement `src/standards.rs` (`/service-standards/v3/*`, `/international-service-standards/v3/*`, `/service-standards-files/v3/*` streaming download).
  2. Implement `src/shipping_options.rs` (`/shipping-options/v3/*`).
  3. Implement `src/user_info.rs` (`/oauth2/v3/userinfo` or UserInfo 3.0 claims).
- **Phase 7 — Enterprise Logistics (Containers, Adjustments, Appointments, NCOA):**
  1. Implement `src/containers.rs` (`IMcb` aggregate tracking).
  2. Implement `src/adjustments.rs` (PIC discrepancy queries).
  3. Implement `src/appointments.rs` (FAST drop-ship appointments) and `src/ncoa.rs`.
- **Phase 8 — Event-Driven Webhooks & Sub-Endpoint Completion:**
  1. Implement `src/subscriptions.rs` for Tracking, Addresses, Adjustments, and Disputes webhook CRUD + signature verification helpers.
  2. Fill remaining sub-endpoints in `prices` (`base-rates-list`, `extra-service-rates`), `locations` (collection boxes), and `labels` (return labels, `v3r2` tracking).
