//! Strongly-typed, async Rust SDK for the USPS v3 REST API ecosystem.
//!
//! # Quick Start
//!
//! ```no_run
//! use usps_v3_sdk::{Environment, UspsClient};
//!
//! # async fn run() -> usps_v3_sdk::Result<()> {
//! let client = UspsClient::builder("client-id", "client-secret")
//!     .environment(Environment::Sandbox)
//!     .build()?;
//! println!("Configured base URL: {}", client.base_url());
//! # Ok(())
//! # }
//! ```

#![deny(missing_docs)]

pub mod addresses;
mod auth;
pub mod client;
pub mod config;
pub mod error;
pub mod labels;
pub mod locations;
pub mod payments;
pub mod pickup;
pub mod prices;
pub mod scan_forms;
mod serde_helpers;
pub mod shipping_options;
pub mod standards;
pub mod tracking;
mod transport;
pub mod user_info;

pub use client::{UspsClient, UspsClientBuilder};
pub use config::{ClientConfig, Environment, PRODUCTION_BASE_URL, RetryConfig, SANDBOX_BASE_URL};
pub use error::{ApiError, ApiErrorDetail, Result, UspsError};
