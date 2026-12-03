# usps-v3-sdk

Async-only, strongly-typed Rust SDK (`usps-v3-sdk`, Rust Edition 2024, MSRV `1.85`) for the USPS v3 REST API ecosystem, managed with Cargo (`Cargo.lock` tracked in Git).

## VALIDATION

- Run all four CI checks before finishing any change: `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all-features`, and `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`.
- Verify `crates.io` packaging excludes `docs/history/**` with `cargo package --list` or `cargo publish --dry-run` when touching `Cargo.toml` or `docs/`.

## WHERE TO LOOK

- For architecture, USPS v3 API coverage status, and extension plans, see `docs/TECHNICAL_MANUAL.md`.
- For sequential phase and prompt history, see `docs/history/HISTORY.md`.
- For shared `YYYY-MM-DD` `time::Date` serialization helpers, see `src/serde_helpers.rs`.
- For TLS feature selection (`rustls-tls` default, optional `native-tls`) and crate-wide lints, see `Cargo.toml` and `clippy.toml`.

## INVARIANTS

- The transport layer retries `429`, `5xx`, and timeout/connect failures only on idempotent methods (`GET`, `PUT`, `DELETE`, `HEAD`, `OPTIONS`); never retry `POST` or `PATCH` on `429` or `5xx`.
- On `401 Unauthorized`, the transport invalidates the cached OAuth2 token once and replays the request once regardless of HTTP method.
- OAuth2 `client_secret`, bearer tokens, and `X-Payment-Authorization-Token` values must stay wrapped in `secrecy::SecretString`, redact in `Debug`, and expose secrets only when constructing HTTP requests.
- The crate forbids `unsafe_code`, denies `missing_docs`, and denies `unwrap_used`, `expect_used`, and `panic` in library and example targets (`clippy.toml` permits them in `#[cfg(test)]` only).

## CONVENTIONS

- Apply `#[serde(rename_all = "camelCase")]` on API models and explicitly override USPS uppercase acronyms (`ZIPCode`, `ZIPPlus4`, `originZIPCode`, `destinationZIPCode`, `permitZIPCode`, `CRID`, `MID`, `DPVConfirmation`, `HSTariffNumber`, `SKU`, `fileID`) in both serde attributes and manual `GET` query tuples.
- Validate caller inputs locally (ZIP5, 2-letter state/country codes, positive finite weight, non-empty required lists/IDs) and return `UspsError::InvalidConfig` before issuing HTTP requests.
- Write `wiremock` multipart tests using `ResponseTemplate::set_body_raw(..., "multipart/mixed; boundary=...")` because `set_body_string` overrides `Content-Type` to `text/plain`.
- Update `docs/TECHNICAL_MANUAL.md` and append a numbered entry to `docs/history/HISTORY.md` whenever architecture, public APIs, or project phases change.
- Commit each phase on a scoped branch (`feat/*`, `fix/*`, `docs/*`, `chore/*`) using Conventional Commits and merge to `main`.

## ANTI-PATTERNS

- Do not attach `serde_helpers::{opt_iso_date, iso_date}` to `Deserialize` structs; those modules implement `serialize` only.
- Do not convert binary `multipart/mixed` bodies with `String::from_utf8_lossy` when extending `src/labels.rs`; non-UTF-8 PDF/PNG/TIFF bytes will be corrupted.
- Do not add `Cargo.lock` to `.gitignore` (breaks `--locked` CI) and do not add `docs/history/` to `.gitignore` (excluded from `crates.io` via `Cargo.toml`, tracked in Git).
