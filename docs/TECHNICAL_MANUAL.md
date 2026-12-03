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
