//! Client configuration, USPS environment selection, and retry policy.

use std::time::Duration;

use secrecy::SecretString;
use url::Url;

use crate::error::{Result, UspsError};

/// Official USPS v3 Production API base URL.
pub const PRODUCTION_BASE_URL: &str = "https://apis.usps.com";

/// Official USPS v3 Testing Environment for Mailers (TEM / Sandbox) base URL.
pub const SANDBOX_BASE_URL: &str = "https://apis-tem.usps.com";

/// Target USPS v3 API environment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Environment {
    /// Production USPS v3 environment (`https://apis.usps.com`).
    #[default]
    Production,
    /// Sandbox / Testing Environment for Mailers (`https://apis-tem.usps.com`).
    Sandbox,
    /// Custom base URL (e.g., local mock server or enterprise proxy).
    Custom(Url),
}

impl Environment {
    /// Resolves the base URL for this environment.
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::Url`] only if a built-in constant fails to parse
    /// (never expected under normal operation).
    pub fn base_url(&self) -> Result<Url> {
        match self {
            Self::Production => Ok(Url::parse(PRODUCTION_BASE_URL)?),
            Self::Sandbox => Ok(Url::parse(SANDBOX_BASE_URL)?),
            Self::Custom(url) => Ok(url.clone()),
        }
    }
}

/// Retry and backoff configuration for transient failures and rate limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryConfig {
    /// Maximum number of retries after the initial attempt (0 disables retries).
    pub max_retries: u32,
    /// Initial backoff duration before the first retry.
    pub initial_backoff: Duration,
    /// Upper bound for exponential backoff and `Retry-After` delays.
    pub max_backoff: Duration,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_backoff: Duration::from_millis(200),
            max_backoff: Duration::from_secs(10),
        }
    }
}

/// Complete configuration required to construct a [`crate::UspsClient`].
#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// Target USPS API environment.
    pub environment: Environment,
    /// OAuth 2.0 consumer key (`client_id`).
    pub client_id: String,
    /// OAuth 2.0 consumer secret (`client_secret`), redacted in `Debug`.
    pub client_secret: SecretString,
    /// Per-request HTTP timeout.
    pub timeout: Duration,
    /// Retry and backoff policy.
    pub retry: RetryConfig,
    /// Optional custom `User-Agent` header.
    pub user_agent: Option<String>,
}

impl ClientConfig {
    /// Creates a new configuration targeting [`Environment::Production`] with defaults.
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<SecretString>) -> Self {
        Self {
            environment: Environment::Production,
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            timeout: Duration::from_secs(30),
            retry: RetryConfig::default(),
            user_agent: None,
        }
    }

    /// Validates configuration invariants before building a client.
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `client_id` is empty.
    pub fn validate(&self) -> Result<()> {
        if self.client_id.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "client_id must not be empty".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_urls_should_parse() {
        assert_eq!(
            Environment::Production.base_url().unwrap().as_str(),
            "https://apis.usps.com/"
        );
        assert_eq!(
            Environment::Sandbox.base_url().unwrap().as_str(),
            "https://apis-tem.usps.com/"
        );
    }

    #[test]
    fn client_config_debug_should_redact_secret() {
        let cfg = ClientConfig::new("my-id", "super-secret-value");
        let debug_str = format!("{cfg:?}");
        assert!(debug_str.contains("my-id"));
        assert!(!debug_str.contains("super-secret-value"));
    }
}
