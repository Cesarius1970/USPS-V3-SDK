//! USPS Addresses v3 API (`/addresses/v3/*`).

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::error::{Result, UspsError};
use crate::transport::Transport;

/// Client handle for USPS Addresses v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct AddressesClient<'a> {
    transport: &'a Transport,
}

impl<'a> AddressesClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Standardizes and validates a domestic street address (`GET /addresses/v3/address`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if required address fields are missing
    /// or invalid, or [`UspsError::Api`] / [`UspsError::Http`] on request failure.
    pub async fn validate_address(&self, req: &AddressRequest) -> Result<AddressResponse> {
        req.validate()?;
        let mut params: Vec<(&str, String)> = vec![("streetAddress", req.street_address.clone())];
        if let Some(v) = &req.secondary_address {
            params.push(("secondaryAddress", v.clone()));
        }
        if let Some(v) = &req.firm {
            params.push(("firm", v.clone()));
        }
        if let Some(v) = &req.city {
            params.push(("city", v.clone()));
        }
        if let Some(v) = &req.state {
            params.push(("state", v.clone()));
        }
        if let Some(v) = &req.zip_code {
            params.push(("ZIPCode", v.clone()));
        }
        if let Some(v) = &req.zip_plus_4 {
            params.push(("ZIPPlus4", v.clone()));
        }
        let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.transport
            .request_json::<AddressResponse, ()>(
                Method::GET,
                "/addresses/v3/address",
                Some(&refs),
                None,
                None,
            )
            .await
    }

    /// Looks up city and state for a 5-digit ZIP Code (`GET /addresses/v3/city-state`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `zip_code` is not 5 ASCII digits.
    pub async fn city_state(&self, zip_code: &str) -> Result<CityStateResponse> {
        validate_zip5(zip_code)?;
        let params = [("ZIPCode", zip_code)];
        self.transport
            .request_json::<CityStateResponse, ()>(
                Method::GET,
                "/addresses/v3/city-state",
                Some(&params),
                None,
                None,
            )
            .await
    }

    /// Looks up the ZIP Code and ZIP+4 for a street address, city, and state
    /// (`GET /addresses/v3/zipcode`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if required fields are missing or invalid.
    pub async fn zip_code(&self, req: &ZipCodeRequest) -> Result<ZipCodeResponse> {
        req.validate()?;
        let mut params: Vec<(&str, &str)> = vec![
            ("streetAddress", req.street_address.as_str()),
            ("city", req.city.as_str()),
            ("state", req.state.as_str()),
        ];
        if let Some(v) = &req.firm {
            params.push(("firm", v.as_str()));
        }
        if let Some(v) = &req.secondary_address {
            params.push(("secondaryAddress", v.as_str()));
        }
        self.transport
            .request_json::<ZipCodeResponse, ()>(
                Method::GET,
                "/addresses/v3/zipcode",
                Some(&params),
                None,
                None,
            )
            .await
    }
}

/// Request parameters for `GET /addresses/v3/address`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressRequest {
    /// Building number and street name.
    pub street_address: String,
    /// Optional apartment, suite, or unit designator.
    pub secondary_address: Option<String>,
    /// Optional firm or business name.
    pub firm: Option<String>,
    /// City name (required if `zip_code` is omitted).
    pub city: Option<String>,
    /// Two-letter USPS state abbreviation (required if `zip_code` is omitted).
    pub state: Option<String>,
    /// Five-digit ZIP Code.
    #[serde(rename = "ZIPCode")]
    pub zip_code: Option<String>,
    /// Four-digit ZIP+4 extension.
    #[serde(rename = "ZIPPlus4")]
    pub zip_plus_4: Option<String>,
}

impl AddressRequest {
    /// Creates an [`AddressRequest`] with `street_address` and no optional fields yet.
    pub fn new(street_address: impl Into<String>) -> Self {
        Self {
            street_address: street_address.into(),
            secondary_address: None,
            firm: None,
            city: None,
            state: None,
            zip_code: None,
            zip_plus_4: None,
        }
    }

    /// Sets `city` and `state`.
    #[must_use]
    pub fn city_state(mut self, city: impl Into<String>, state: impl Into<String>) -> Self {
        self.city = Some(city.into());
        self.state = Some(state.into());
        self
    }

    /// Sets the 5-digit `ZIPCode`.
    #[must_use]
    pub fn zip_code(mut self, zip_code: impl Into<String>) -> Self {
        self.zip_code = Some(zip_code.into());
        self
    }

    /// Sets `secondaryAddress`.
    #[must_use]
    pub fn secondary_address(mut self, secondary: impl Into<String>) -> Self {
        self.secondary_address = Some(secondary.into());
        self
    }

    fn validate(&self) -> Result<()> {
        if self.street_address.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "street_address must not be empty".to_owned(),
            ));
        }
        if let Some(state) = &self.state {
            validate_state(state)?;
        }
        if let Some(zip) = &self.zip_code {
            validate_zip5(zip)?;
        }
        let has_city_state =
            self.city.as_deref().is_some_and(|c| !c.trim().is_empty()) && self.state.is_some();
        if !has_city_state && self.zip_code.is_none() {
            return Err(UspsError::InvalidConfig(
                "either (city + state) or zip_code must be provided".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Request parameters for `GET /addresses/v3/zipcode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipCodeRequest {
    /// Building number and street name.
    pub street_address: String,
    /// City name.
    pub city: String,
    /// Two-letter USPS state abbreviation.
    pub state: String,
    /// Optional firm or business name.
    pub firm: Option<String>,
    /// Optional apartment, suite, or unit designator.
    pub secondary_address: Option<String>,
}

impl ZipCodeRequest {
    /// Creates a new [`ZipCodeRequest`].
    pub fn new(
        street_address: impl Into<String>,
        city: impl Into<String>,
        state: impl Into<String>,
    ) -> Self {
        Self {
            street_address: street_address.into(),
            city: city.into(),
            state: state.into(),
            firm: None,
            secondary_address: None,
        }
    }

    fn validate(&self) -> Result<()> {
        if self.street_address.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "street_address must not be empty".to_owned(),
            ));
        }
        if self.city.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "city must not be empty".to_owned(),
            ));
        }
        validate_state(&self.state)
    }
}

/// Standardized address details returned by USPS Addresses v3.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandardizedAddress {
    /// Standardized street address.
    pub street_address: Option<String>,
    /// Standardized secondary address.
    pub secondary_address: Option<String>,
    /// Standardized city name.
    pub city: Option<String>,
    /// Two-letter USPS state abbreviation.
    pub state: Option<String>,
    /// Five-digit ZIP Code.
    #[serde(rename = "ZIPCode")]
    pub zip_code: Option<String>,
    /// Four-digit ZIP+4 extension.
    #[serde(rename = "ZIPPlus4")]
    pub zip_plus_4: Option<String>,
    /// Urbanization name (for Puerto Rico addresses).
    pub urbanization: Option<String>,
}

/// Delivery point and carrier metadata returned by `/addresses/v3/address`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressAdditionalInfo {
    /// Delivery point code.
    pub delivery_point: Option<String>,
    /// Carrier route identifier.
    pub carrier_route: Option<String>,
    /// DPV confirmation indicator (`Y`, `D`, `S`, `N`).
    #[serde(rename = "DPVConfirmation")]
    pub dpv_confirmation: Option<String>,
    /// Business indicator (`Y`/`N`).
    pub business: Option<String>,
    /// Vacant indicator (`Y`/`N`).
    pub vacant: Option<String>,
}

/// Correction or match note returned by USPS Addresses v3.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AddressNote {
    /// Note code.
    pub code: Option<String>,
    /// Human-readable description.
    pub text: Option<String>,
}

/// Response from `GET /addresses/v3/address`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressResponse {
    /// Firm name, if matched.
    pub firm: Option<String>,
    /// Standardized address object.
    pub address: StandardizedAddress,
    /// Additional delivery point metadata.
    pub additional_info: Option<AddressAdditionalInfo>,
    /// Address corrections applied.
    #[serde(default)]
    pub corrections: Vec<AddressNote>,
    /// Match descriptions.
    #[serde(default)]
    pub matches: Vec<AddressNote>,
    /// Non-fatal warnings.
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Response from `GET /addresses/v3/city-state`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CityStateResponse {
    /// City name for the requested ZIP Code.
    pub city: String,
    /// Two-letter state abbreviation.
    pub state: String,
    /// Five-digit ZIP Code.
    #[serde(rename = "ZIPCode")]
    pub zip_code: String,
}

/// Response from `GET /addresses/v3/zipcode`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipCodeResponse {
    /// Firm name, if any.
    pub firm: Option<String>,
    /// Standardized address with resolved ZIP Code and ZIP+4.
    pub address: StandardizedAddress,
}

pub(crate) fn validate_zip5(zip: &str) -> Result<()> {
    if zip.len() == 5 && zip.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(UspsError::InvalidConfig(format!(
        "ZIPCode must be exactly 5 ASCII digits, got '{zip}'"
    )))
}

fn validate_state(state: &str) -> Result<()> {
    if state.len() == 2 && state.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Ok(());
    }
    Err(UspsError::InvalidConfig(format!(
        "state must be a 2-letter USPS abbreviation, got '{state}'"
    )))
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    async fn mock_client(server: &MockServer) -> UspsClient {
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_addr",
                "expires_in": 3600
            })))
            .mount(server)
            .await;

        UspsClient::builder("id", "secret")
            .custom_base_url(&server.uri())
            .unwrap()
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn validate_address_should_parse_standardized_response() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("GET"))
            .and(path("/addresses/v3/address"))
            .and(query_param("streetAddress", "1600 Pennsylvania Ave NW"))
            .and(query_param("ZIPCode", "20500"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "address": {
                    "streetAddress": "1600 PENNSYLVANIA AVE NW",
                    "city": "WASHINGTON",
                    "state": "DC",
                    "ZIPCode": "20500",
                    "ZIPPlus4": "0005"
                },
                "additionalInfo": {
                    "DPVConfirmation": "Y",
                    "business": "Y"
                },
                "corrections": [],
                "matches": [{"code": "31", "text": "Single Response - exact match"}],
                "warnings": []
            })))
            .mount(&server)
            .await;

        let res = client
            .addresses()
            .validate_address(&AddressRequest::new("1600 Pennsylvania Ave NW").zip_code("20500"))
            .await
            .unwrap();

        assert_eq!(res.address.zip_plus_4.as_deref(), Some("0005"));
        assert_eq!(
            res.additional_info.unwrap().dpv_confirmation.as_deref(),
            Some("Y")
        );
    }

    #[tokio::test]
    async fn city_state_should_reject_invalid_zip_locally() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        let err = client.addresses().city_state("123").await.unwrap_err();
        assert!(matches!(err, UspsError::InvalidConfig(_)));
    }

    #[tokio::test]
    async fn zip_code_lookup_should_return_resolved_zip() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("GET"))
            .and(path("/addresses/v3/zipcode"))
            .and(query_param("city", "New York"))
            .and(query_param("state", "NY"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "address": {
                    "streetAddress": "350 5TH AVE",
                    "city": "NEW YORK",
                    "state": "NY",
                    "ZIPCode": "10118",
                    "ZIPPlus4": "0110"
                }
            })))
            .mount(&server)
            .await;

        let res = client
            .addresses()
            .zip_code(&ZipCodeRequest::new("350 5th Ave", "New York", "NY"))
            .await
            .unwrap();
        assert_eq!(res.address.zip_code.as_deref(), Some("10118"));
    }
}
