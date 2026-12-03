//! Top-level USPS v3 client and builder.

use std::sync::Arc;
use std::time::Duration;

use secrecy::SecretString;
use url::Url;

use crate::addresses::AddressesClient;
use crate::auth::{Credentials, TokenProvider};
use crate::config::{ClientConfig, Environment, RetryConfig};
use crate::error::{Result, UspsError};
use crate::labels::LabelsClient;
use crate::locations::LocationsClient;
use crate::payments::PaymentsClient;
use crate::pickup::PickupClient;
use crate::prices::PricesClient;
use crate::scan_forms::ScanFormsClient;
use crate::shipping_options::ShippingOptionsClient;
use crate::standards::StandardsClient;
use crate::tracking::TrackingClient;
use crate::transport::Transport;
use crate::user_info::UserInfoClient;

/// Async client for the USPS v3 REST API ecosystem.
#[derive(Debug, Clone)]
pub struct UspsClient {
    transport: Transport,
}

impl UspsClient {
    /// Creates a new [`UspsClientBuilder`] targeting [`Environment::Production`].
    pub fn builder(
        client_id: impl Into<String>,
        client_secret: impl Into<SecretString>,
    ) -> UspsClientBuilder {
        UspsClientBuilder::new(client_id, client_secret)
    }

    /// Constructs a [`UspsClient`] from an explicit [`ClientConfig`].
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if configuration is invalid or
    /// [`UspsError::Http`] if the underlying `reqwest::Client` cannot be built.
    pub fn new(config: ClientConfig) -> Result<Self> {
        config.validate()?;
        let base_url = config.environment.base_url()?;

        let mut http_builder = reqwest::Client::builder().timeout(config.timeout);
        if let Some(ua) = &config.user_agent {
            http_builder = http_builder.user_agent(ua);
        } else {
            http_builder = http_builder.user_agent(concat!(
                env!("CARGO_PKG_NAME"),
                "/",
                env!("CARGO_PKG_VERSION")
            ));
        }

        let http = http_builder.build()?;
        let auth = Arc::new(TokenProvider::new(
            http.clone(),
            &base_url,
            Credentials {
                client_id: config.client_id,
                client_secret: config.client_secret,
            },
        )?);

        Ok(Self {
            transport: Transport::new(http, base_url, auth, config.retry),
        })
    }

    /// Returns the configured base URL for this client.
    #[must_use]
    pub fn base_url(&self) -> &Url {
        self.transport.base_url()
    }

    /// Returns a handle for the USPS Addresses v3 API (`/addresses/v3/*`).
    #[must_use]
    pub const fn addresses(&self) -> AddressesClient<'_> {
        AddressesClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Locations v3 API (`/locations/v3/*`).
    #[must_use]
    pub const fn locations(&self) -> LocationsClient<'_> {
        LocationsClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Domestic & International Prices v3 APIs.
    #[must_use]
    pub const fn prices(&self) -> PricesClient<'_> {
        PricesClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Tracking v3 API (`/tracking/v3/*`).
    #[must_use]
    pub const fn tracking(&self) -> TrackingClient<'_> {
        TrackingClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Carrier Pickup v3 API (`/pickup/v3/*`).
    #[must_use]
    pub const fn pickup(&self) -> PickupClient<'_> {
        PickupClient::new(&self.transport)
    }

    /// Returns a handle for the USPS SCAN Forms v3 API (`/scan-forms/v3/*`).
    #[must_use]
    pub const fn scan_forms(&self) -> ScanFormsClient<'_> {
        ScanFormsClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Payments v3 API (`/payments/v3/*`).
    #[must_use]
    pub const fn payments(&self) -> PaymentsClient<'_> {
        PaymentsClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Domestic & International Labels v3 APIs.
    #[must_use]
    pub const fn labels(&self) -> LabelsClient<'_> {
        LabelsClient::new(&self.transport)
    }

    /// Returns a handle for USPS Service Standards v3 APIs.
    #[must_use]
    pub const fn standards(&self) -> StandardsClient<'_> {
        StandardsClient::new(&self.transport)
    }

    /// Returns a handle for the USPS Shipping Options v3 API (`/shipments/v3/options/*`).
    #[must_use]
    pub const fn shipping_options(&self) -> ShippingOptionsClient<'_> {
        ShippingOptionsClient::new(&self.transport)
    }

    /// Returns a handle for the USPS `UserInfo` 3.0 API (`/oauth2-oidc/v3/userinfo`).
    #[must_use]
    pub const fn user_info(&self) -> UserInfoClient<'_> {
        UserInfoClient::new(&self.transport)
    }

    /// Verifies credentials by acquiring or returning a cached `OAuth2` bearer token.
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::Auth`] or [`UspsError::Http`] if token acquisition fails.
    pub async fn verify_auth(&self) -> Result<()> {
        self.transport.verify_auth().await
    }

    #[allow(dead_code)]
    pub(crate) fn transport(&self) -> &Transport {
        &self.transport
    }
}

/// Fluent builder for [`UspsClient`].
#[derive(Debug, Clone)]
pub struct UspsClientBuilder {
    config: ClientConfig,
}

impl UspsClientBuilder {
    /// Starts a builder with required OAuth 2.0 `client_id` and `client_secret`.
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<SecretString>) -> Self {
        Self {
            config: ClientConfig::new(client_id, client_secret),
        }
    }

    /// Sets the target USPS environment.
    #[must_use]
    pub fn environment(mut self, environment: Environment) -> Self {
        self.config.environment = environment;
        self
    }

    /// Targets the USPS Testing Environment for Mailers (`Sandbox`).
    #[must_use]
    pub fn sandbox(mut self) -> Self {
        self.config.environment = Environment::Sandbox;
        self
    }

    /// Targets a custom base URL (useful for testing or proxies).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::Url`] if `url` cannot be parsed.
    pub fn custom_base_url(mut self, url: &str) -> Result<Self> {
        self.config.environment = Environment::Custom(Url::parse(url)?);
        Ok(self)
    }

    /// Sets the per-request HTTP timeout.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.config.timeout = timeout;
        self
    }

    /// Sets the retry and backoff configuration.
    #[must_use]
    pub fn retry_config(mut self, retry: RetryConfig) -> Self {
        self.config.retry = retry;
        self
    }

    /// Sets a custom `User-Agent` header.
    #[must_use]
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.config.user_agent = Some(user_agent.into());
        self
    }

    /// Builds the configured [`UspsClient`].
    ///
    /// # Errors
    ///
    /// Returns [`UspsError`] if configuration validation or HTTP client initialization fails.
    pub fn build(self) -> Result<UspsClient> {
        if self.config.timeout.is_zero() {
            return Err(UspsError::InvalidConfig(
                "timeout must be greater than zero".to_owned(),
            ));
        }
        UspsClient::new(self.config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_should_reject_empty_client_id() {
        let err = UspsClient::builder("  ", "secret").build().unwrap_err();
        assert!(matches!(err, UspsError::InvalidConfig(_)));
    }

    #[test]
    fn builder_should_configure_sandbox_url() {
        let client = UspsClient::builder("id", "secret")
            .sandbox()
            .build()
            .unwrap();
        assert_eq!(client.base_url().as_str(), "https://apis-tem.usps.com/");
    }
}
