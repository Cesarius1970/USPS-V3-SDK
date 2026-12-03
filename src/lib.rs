//! Strongly-typed, async Rust SDK for the USPS v3 REST API ecosystem.
//!
//! This crate is being built incrementally. Phase 0 establishes crate
//! structure, lints, governance documentation, and CI verification.

#![deny(missing_docs)]

/// Crate version reported in metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_is_non_empty() {
        assert_ne!(VERSION, "");
    }
}
