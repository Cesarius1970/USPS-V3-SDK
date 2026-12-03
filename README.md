# usps-v3-sdk

Strongly-typed, async Rust SDK for the USPS v3 REST API ecosystem.

> **Status:** Phase 0 initialized (crate skeleton, governance docs, and CI). API modules are being implemented incrementally.

## Features

- Async-first client built on `tokio` and `reqwest` (`rustls-tls` by default, optional `native-tls`)
- Thread-safe OAuth 2.0 `client_credentials` authentication with automatic token refresh
- Redacted credential `Debug` implementations via `secrecy`
- Typed error hierarchy via `thiserror`
- Idempotency-aware retries with exponential backoff, jitter, and `429 Retry-After` support

## License

Dual-licensed under either:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option.

Copyright (c) 2026 César A Vergara Buenaventura <cesarvergarab@gmail.com>
