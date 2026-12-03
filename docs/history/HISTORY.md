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
